extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write;
use uefi::CString16;
use uefi::boot;
use uefi::fs::{FileSystem, PathBuf};
use uefi::proto::console::text::{Color, Key, ScanCode};
use uefi::system;

fn open_fs() -> Option<FileSystem> {
    let sfs = boot::get_image_file_system(boot::image_handle()).ok()?;
    Some(FileSystem::new(sfs))
}

pub fn open_editor(uefi_path: &str) {
    let Ok(cpath) = CString16::try_from(uefi_path) else {
        return;
    };
    let path = PathBuf::from(cpath);

    let initial = open_fs()
        .and_then(|mut fs| fs.read_to_string(&path).ok())
        .unwrap_or_default();

    let mut lines: Vec<String> = if initial.is_empty() {
        alloc::vec![String::new()]
    } else {
        initial.lines().map(ToString::to_string).collect()
    };

    let mut row = 0usize;
    let mut col = 0usize;
    let mut status_msg = String::from("F2: Save | Esc: Exit");

    loop {
        system::with_stdout(|stdout| {
            let (cols, rows) = stdout
                .current_mode()
                .ok()
                .flatten()
                .map(|m| (m.columns(), m.rows()))
                .unwrap_or((80, 25));

            let _ = stdout.enable_cursor(true);
            let _ = stdout.clear();
            let _ = stdout.set_color(Color::Black, Color::LightGray);
            let _ = stdout.set_cursor_position(0, 0);
            let _ = write!(
                stdout,
                " refi edit: {:<width$}",
                uefi_path,
                width = cols.saturating_sub(12)
            );

            let max_body = rows.saturating_sub(2);
            for (i, line) in lines.iter().take(max_body).enumerate() {
                let _ = stdout.set_cursor_position(0, i + 1);
                if i == row {
                    let mut printed = 0usize;
                    for (c_idx, ch) in line.chars().take(cols).enumerate() {
                        if c_idx == col {
                            let _ = stdout.set_color(Color::Black, Color::LightGray);
                        } else {
                            let _ = stdout.set_color(Color::LightGray, Color::Black);
                        }
                        let _ = write!(stdout, "{ch}");
                        printed += 1;
                    }
                    if col >= printed && printed < cols {
                        let _ = stdout.set_color(Color::Black, Color::LightGray);
                        let _ = write!(stdout, " ");
                    }
                    let _ = stdout.set_color(Color::LightGray, Color::Black);
                } else {
                    let _ = stdout.set_color(Color::LightGray, Color::Black);
                    let clipped: String = line.chars().take(cols).collect();
                    let _ = write!(stdout, "{clipped}");
                }
            }

            let _ = stdout.set_color(Color::Yellow, Color::Red);
            let _ = stdout.set_cursor_position(0, rows.saturating_sub(1));
            let _ = write!(
                stdout,
                " {:<width$}",
                status_msg,
                width = cols.saturating_sub(1)
            );
            let _ = stdout.set_color(Color::LightGray, Color::Black);

            let cursor_x = col.min(cols.saturating_sub(1));
            let cursor_y = (row + 1).min(rows.saturating_sub(2));
            let _ = stdout.set_cursor_position(cursor_x, cursor_y);
        });

        match crate::read_key() {
            Key::Special(ScanCode::ESCAPE) => break,
            Key::Special(ScanCode::FUNCTION_2) => {
                let content = lines.join("\n") + "\n";
                status_msg = match open_fs().map(|mut fs| fs.write(&path, content.as_bytes())) {
                    Some(Ok(())) => String::from("Saved! (Esc to exit)"),
                    _ => String::from("Error saving file"),
                };
            }
            Key::Special(ScanCode::UP) => {
                row = row.saturating_sub(1);
                col = col.min(lines[row].chars().count());
            }
            Key::Special(ScanCode::DOWN) => {
                if row + 1 < lines.len() {
                    row += 1;
                    col = col.min(lines[row].chars().count());
                }
            }
            Key::Special(ScanCode::LEFT) => {
                col = col.saturating_sub(1);
            }
            Key::Special(ScanCode::RIGHT) => {
                let len = lines[row].chars().count();
                if col < len {
                    col += 1;
                }
            }
            Key::Printable(ch) => {
                let c = char::from(ch);
                if c == '\r' || c == '\n' {
                    let byte_idx = lines[row]
                        .char_indices()
                        .nth(col)
                        .map(|(i, _)| i)
                        .unwrap_or(lines[row].len());
                    let tail = lines[row].split_off(byte_idx);
                    row += 1;
                    col = 0;
                    lines.insert(row, tail);
                } else if c == '\x08' {
                    if col > 0 {
                        let byte_idx = lines[row]
                            .char_indices()
                            .nth(col - 1)
                            .map(|(i, _)| i)
                            .unwrap_or(0);
                        lines[row].remove(byte_idx);
                        col -= 1;
                    } else if row > 0 {
                        let current = lines.remove(row);
                        row -= 1;
                        col = lines[row].chars().count();
                        lines[row].push_str(&current);
                    }
                } else if !c.is_control() {
                    let byte_idx = lines[row]
                        .char_indices()
                        .nth(col)
                        .map(|(i, _)| i)
                        .unwrap_or(lines[row].len());
                    lines[row].insert(byte_idx, c);
                    col += 1;
                }
            }
            _ => {}
        }
    }
}
