#![no_std]
#![no_main]

extern crate alloc;

mod config;
mod editor;
mod linux;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write;
use uefi::CString16;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
use uefi::fs::{FileSystem, PathBuf};
use uefi::prelude::*;
use uefi::proto::console::text::{Color, Key, ScanCode};
use uefi::proto::device_path::text::{AllowShortcuts, DevicePathToText, DisplayOnly};
use uefi::proto::loaded_image::LoadedImage;
use uefi::system;

use config::{
    GlobalConfig, LoadedEntry, MenuColor, entry_id_from_filename, parse_entry_conf,
    parse_rload_conf,
};

fn open_fs() -> Option<FileSystem> {
    let sfs = boot::get_image_file_system(boot::image_handle()).ok()?;
    Some(FileSystem::new(sfs))
}

fn read_global_config() -> GlobalConfig {
    let Some(mut fs) = open_fs() else {
        return GlobalConfig::default();
    };
    let Ok(path) = CString16::try_from("\\refi\\rload.conf") else {
        return GlobalConfig::default();
    };
    let path = PathBuf::from(path);
    match fs.read_to_string(&path) {
        Ok(text) => parse_rload_conf(&text),
        Err(_) => GlobalConfig::default(),
    }
}

fn push_entry_file(
    fs: &mut FileSystem,
    full_path: &str,
    file_name: &str,
    out: &mut Vec<LoadedEntry>,
) {
    let Some(id) = entry_id_from_filename(file_name) else {
        return;
    };
    let Ok(cpath) = CString16::try_from(full_path) else {
        return;
    };
    let path = PathBuf::from(cpath);
    if let Ok(text) = fs.read_to_string(&path) {
        out.push(LoadedEntry {
            id,
            file_path: full_path.to_string(),
            entry: parse_entry_conf(&text),
        });
    }
}

fn load_entries(cfg: &GlobalConfig) -> Vec<LoadedEntry> {
    let mut entries = Vec::new();
    let Some(mut fs) = open_fs() else {
        return entries;
    };

    let targets: Vec<String> = if cfg.loads.is_empty() {
        vec![String::from("\\refi\\menu")]
    } else {
        cfg.loads
            .iter()
            .filter(|r| r.enabled)
            .map(|r| r.path.clone())
            .collect()
    };

    for target in targets {
        let Ok(ctarget) = CString16::try_from(target.as_str()) else {
            continue;
        };
        let path = PathBuf::from(ctarget);

        if let Ok(iter) = fs.read_dir(&path) {
            for info in iter.flatten() {
                let name = info.file_name().to_string();
                let full = format!("{target}\\{name}");
                push_entry_file(&mut fs, &full, &name, &mut entries);
            }
        } else {
            let file_name = target.rsplit('\\').next().unwrap_or(&target);
            push_entry_file(&mut fs, &target, file_name, &mut entries);
        }
    }

    entries
}

fn current_efi_path() -> String {
    let img = boot::image_handle();
    let Ok(loaded) = boot::open_protocol_exclusive::<LoadedImage>(img) else {
        return String::from("(unknown .efi path)");
    };
    let Some(dp) = loaded.file_path() else {
        return String::from("(unknown .efi path)");
    };
    let Ok(to_text_handle) = boot::get_handle_for_protocol::<DevicePathToText>() else {
        return String::from("(unknown .efi path)");
    };
    let Ok(to_text) = (unsafe {
        boot::open_protocol::<DevicePathToText>(
            OpenProtocolParams {
                handle: to_text_handle,
                agent: img,
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )
    }) else {
        return String::from("(unknown .efi path)");
    };
    to_text
        .convert_device_path_to_text(dp, DisplayOnly(true), AllowShortcuts(false))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| String::from("(unknown .efi path)"))
}

pub fn read_key() -> Key {
    loop {
        if let Ok(Some(key)) = system::with_stdin(|stdin| stdin.read_key()) {
            return key;
        }
        let mut events = [system::with_stdin(|stdin| stdin.wait_for_key_event()).unwrap()];
        let _ = boot::wait_for_event(&mut events);
    }
}

fn draw_footer(efi_path: &str) {
    system::with_stdout(|stdout| {
        let saved = stdout.cursor_position();
        if let Ok(Some(mode)) = stdout.current_mode() {
            let last_row = mode.rows().saturating_sub(1);
            let _ = stdout.set_cursor_position(0, last_row);
            let _ = write!(stdout, "{efi_path}");
        }
        let _ = stdout.set_cursor_position(saved.0, saved.1);
    });
}

fn draw_main_screen(cfg: &GlobalConfig, efi_path: &str) {
    let cli_active = !cfg.menu || cfg.keepcli;
    system::with_stdout(|stdout| {
        let _ = stdout.set_color(Color::LightGray, Color::Black);
        let _ = stdout.clear();
        let _ = writeln!(stdout, "refiloader");
        let _ = writeln!(stdout, "Version {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(stdout);
        let _ = writeln!(
            stdout,
            "BIOS Version: {} (rev 0x{:x})",
            system::firmware_vendor(),
            system::firmware_revision()
        );
        let _ = writeln!(stdout);
        let _ = writeln!(stdout, "Press M to show a menu if it is configured.");
        let _ = writeln!(
            stdout,
            "If it is not configured, please type the name of your"
        );
        let _ = writeln!(
            stdout,
            "entry that you configured on /boot/refi/menu/nameofentry.conf"
        );
        let _ = writeln!(
            stdout,
            "on the command line. You can list entries with list command."
        );
        let _ = writeln!(stdout);
        if cli_active {
            let _ = write!(stdout, "refi: ");
        }
    });
    draw_footer(efi_path);
}

fn uefi_bg_color(color: MenuColor) -> Color {
    match color {
        MenuColor::Black => Color::Black,
        MenuColor::Blue => Color::Blue,
        MenuColor::Green => Color::Green,
        MenuColor::Cyan => Color::Cyan,
        MenuColor::Red => Color::Red,
        MenuColor::Magenta => Color::Magenta,
        MenuColor::Brown => Color::Brown,
        MenuColor::LightGray => Color::LightGray,
    }
}

fn show_menu(entries: &[LoadedEntry], menu_color: MenuColor, efi_path: &str) -> Option<usize> {
    let mut selected = 0usize;
    let box_width = 34usize;
    let inner = box_width - 4;
    let block = "\u{2588}";
    let bg = uefi_bg_color(menu_color);
    let (sel_fg, sel_bg) = if menu_color == MenuColor::LightGray {
        (Color::White, Color::Black)
    } else {
        (Color::Black, Color::LightGray)
    };

    loop {
        let (start_col, start_row) = system::with_stdout(|stdout| {
            let (cols, rows) = stdout
                .current_mode()
                .ok()
                .flatten()
                .map(|m| (m.columns(), m.rows()))
                .unwrap_or((80, 25));

            let col = (cols / 2).min(cols.saturating_sub(box_width + 2));
            let visible_items = entries.len().max(1);
            let box_height = visible_items + 4;
            let row = rows.saturating_sub(box_height) / 2;

            let title = " refiloader ";
            let right_pad = inner.saturating_sub(title.len());
            let _ = stdout.set_cursor_position(col, row);
            let _ = stdout.set_color(Color::Yellow, Color::Black);
            let _ = write!(stdout, "{block}{block}");
            let _ = stdout.set_color(Color::Yellow, bg);
            let _ = write!(stdout, "{title}");
            let _ = stdout.set_color(Color::Yellow, Color::Black);
            for _ in 0..(right_pad + 2) {
                let _ = write!(stdout, "{block}");
            }

            let _ = stdout.set_cursor_position(col, row + 1);
            let _ = stdout.set_color(Color::Yellow, Color::Black);
            let _ = write!(stdout, "{block}");
            let _ = stdout.set_color(Color::Yellow, bg);
            let _ = write!(stdout, " {:<inner$} ", "Select entry (Up/Down/Enter)");
            let _ = stdout.set_color(Color::Yellow, Color::Black);
            let _ = write!(stdout, "{block}");

            if entries.is_empty() {
                let _ = stdout.set_cursor_position(col, row + 2);
                let _ = stdout.set_color(Color::Yellow, Color::Black);
                let _ = write!(stdout, "{block}");
                let _ = stdout.set_color(Color::LightGray, bg);
                let _ = write!(stdout, " {:<inner$} ", "(no .conf entries found)");
                let _ = stdout.set_color(Color::Yellow, Color::Black);
                let _ = write!(stdout, "{block}");
            } else {
                for (i, item) in entries.iter().enumerate() {
                    let label = format!("{} [{}]", item.display_name(), item.id);
                    let clipped: String = label.chars().take(inner).collect();
                    let _ = stdout.set_cursor_position(col, row + 2 + i);
                    let _ = stdout.set_color(Color::Yellow, Color::Black);
                    let _ = write!(stdout, "{block}");
                    if i == selected {
                        let _ = stdout.set_color(sel_fg, sel_bg);
                    } else {
                        let _ = stdout.set_color(Color::White, bg);
                    }
                    let _ = write!(stdout, " {clipped:<inner$} ");
                    let _ = stdout.set_color(Color::Yellow, Color::Black);
                    let _ = write!(stdout, "{block}");
                }
            }

            let _ = stdout.set_color(Color::Yellow, Color::Black);
            let _ = stdout.set_cursor_position(col, row + 2 + visible_items);
            for _ in 0..box_width {
                let _ = write!(stdout, "{block}");
            }
            let _ = stdout.set_color(Color::LightGray, Color::Black);

            (col, row)
        });
        draw_footer(efi_path);

        match read_key() {
            Key::Special(ScanCode::UP) if !entries.is_empty() => {
                selected = selected.checked_sub(1).unwrap_or(entries.len() - 1);
            }
            Key::Special(ScanCode::DOWN) if !entries.is_empty() => {
                selected = (selected + 1) % entries.len();
            }
            Key::Special(ScanCode::ESCAPE) => {
                let visible_items = entries.len().max(1);
                system::with_stdout(|stdout| {
                    let _ = stdout.set_color(Color::LightGray, Color::Black);
                    for r in 0..(visible_items + 3) {
                        let _ = stdout.set_cursor_position(start_col, start_row + r);
                        let _ = write!(stdout, "{:box_width$}", "");
                    }
                });
                return None;
            }
            Key::Printable(ch) => {
                let c = char::from(ch);
                if (c == '\r' || c == '\n') && !entries.is_empty() {
                    return Some(selected);
                }
            }
            _ => {}
        }
    }
}

fn resolve_edit_path(target: &str, entries: &[LoadedEntry]) -> Option<String> {
    let name = target.trim();
    if name.is_empty() {
        return None;
    }
    if name.eq_ignore_ascii_case("rload") || name.eq_ignore_ascii_case("rload.conf") {
        return Some(String::from("\\refi\\rload.conf"));
    }
    if let Some(found) = entries.iter().find(|e| e.id.eq_ignore_ascii_case(name)) {
        return Some(found.file_path.clone());
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Some(config::normalize_uefi_path(name));
    }
    let with_ext = if name.to_ascii_lowercase().ends_with(".conf") {
        format!("\\refi\\menu\\{name}")
    } else {
        format!("\\refi\\menu\\{name}.conf")
    };
    Some(with_ext)
}

#[entry]
fn main() -> Status {
    let mut cfg = read_global_config();
    let mut entries = load_entries(&cfg);
    let efi_path = current_efi_path();
    draw_main_screen(&cfg, &efi_path);
    let mut input = String::new();
    loop {
        let cli_active = !cfg.menu || cfg.keepcli;
        match read_key() {
            Key::Printable(ch) => {
                let c = char::from(ch);
                if cfg.menu && input.is_empty() && (c == 'm' || c == 'M') {
                    if let Some(idx) = show_menu(&entries, cfg.menucolor, &efi_path) {
                        launch_entry(&entries[idx], &efi_path);
                    }
                    continue;
                }
                if !cli_active {
                    continue;
                }
                if c == '\r' || c == '\n' {
                    let cmd = input.trim().to_string();
                    input.clear();
                    if let Some(rest) = cmd.strip_prefix("edit") {
                        match resolve_edit_path(rest, &entries) {
                            Some(target_path) => {
                                editor::open_editor(&target_path);
                                cfg = read_global_config();
                                entries = load_entries(&cfg);
                                draw_main_screen(&cfg, &efi_path);
                            }
                            None => {
                                system::with_stdout(|stdout| {
                                    let _ = writeln!(stdout);
                                    let _ =
                                        writeln!(stdout, "usage: edit <entry|rload|/path.conf>");
                                    let _ = write!(stdout, "refi: ");
                                });
                                draw_footer(&efi_path);
                            }
                        }
                        continue;
                    }
                    let chosen_idx = if cmd == "list" || cmd.is_empty() {
                        None
                    } else {
                        entries.iter().position(|e| e.id.eq_ignore_ascii_case(&cmd))
                    };
                    system::with_stdout(|stdout| {
                        let _ = writeln!(stdout);
                        if cmd == "list" {
                            for item in &entries {
                                let _ = writeln!(stdout, "  {} - {}", item.id, item.display_name());
                            }
                        } else if chosen_idx.is_none() && !cmd.is_empty() {
                            let _ = writeln!(stdout, "unknown entry: {cmd}");
                        }
                        if chosen_idx.is_none() {
                            let _ = write!(stdout, "refi: ");
                        }
                    });
                    if let Some(idx) = chosen_idx {
                        launch_entry(&entries[idx], &efi_path);
                    }
                    draw_footer(&efi_path);
                } else if c == '\x08' {
                    if input.pop().is_some() {
                        system::with_stdout(|stdout| {
                            let _ = write!(stdout, "\x08 \x08");
                        });
                    }
                } else if !c.is_control() {
                    input.push(c);
                    system::with_stdout(|stdout| {
                        let _ = write!(stdout, "{c}");
                    });
                }
            }
            Key::Special(ScanCode::ESCAPE) => break,
            _ => {}
        }
    }
    Status::SUCCESS
}
fn launch_entry(chosen: &LoadedEntry, efi_path: &str) {
    system::with_stdout(|stdout| {
        let _ = stdout.clear();
        let _ = writeln!(stdout, "Booting {}...", chosen.display_name());
    });
    draw_footer(efi_path);
    if let Err(err) = linux::boot_linux_entry(&chosen.entry) {
        system::with_stdout(|stdout| {
            let _ = writeln!(stdout, "Boot error: {err}");
        });
        draw_footer(efi_path);
    }
}
