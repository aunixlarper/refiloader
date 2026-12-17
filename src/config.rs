extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Debug, PartialEq, Eq)]
pub struct LoadRule {
    pub path: String,
    pub enabled: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct GlobalConfig {
    pub menu: bool,
    pub keepcli: bool,
    pub menucolor: MenuColor,
    pub loads: Vec<LoadRule>,
}

fn parse_bool(val: &str) -> Option<bool> {
    match val.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

pub fn normalize_uefi_path(target: &str) -> String {
    let trimmed = target.trim();
    let with_root = if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        trimmed.to_string()
    } else {
        let mut s = String::from("\\refi\\");
        s.push_str(trimmed);
        s
    };
    with_root.replace('/', "\\")
}

pub fn parse_rload_conf(content: &str) -> GlobalConfig {
    let mut cfg = GlobalConfig::default();

    for raw in content.lines() {
        let line = match raw.split('#').next() {
            Some(l) => l.trim(),
            None => continue,
        };
        if line.is_empty() {
            continue;
        }

        let Some((lhs, rhs)) = line.rsplit_once(" is ") else {
            continue;
        };
        let lhs = lhs.trim();

        if lhs == "menucolor" {
            if let Some(color) = MenuColor::parse(rhs) {
                cfg.menucolor = color;
            }
            continue;
        }

        let Some(enabled) = parse_bool(rhs) else {
            continue;
        };

        if lhs == "menu" {
            cfg.menu = enabled;
        } else if lhs == "keepcli" {
            cfg.keepcli = enabled;
        } else if let Some(target) = lhs.strip_prefix("load ") {
            let target = target.trim();
            if !target.is_empty() {
                cfg.loads.push(LoadRule {
                    path: normalize_uefi_path(target),
                    enabled,
                });
            }
        }
    }

    cfg
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BootEntry {
    pub title: Option<String>,
    pub kernel: Option<String>,
    pub initrd: Option<String>,
    pub cmdline: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LoadedEntry {
    pub id: String,
    pub file_path: String,
    pub entry: BootEntry,
}

impl LoadedEntry {
    pub fn display_name(&self) -> &str {
        self.entry.title.as_deref().unwrap_or(&self.id)
    }
}

pub fn entry_id_from_filename(filename: &str) -> Option<String> {
    let len = filename.len();
    if len <= 5 {
        return None;
    }
    let (stem, ext) = filename.split_at(len - 5);
    ext.eq_ignore_ascii_case(".conf").then(|| stem.to_string())
}

pub fn parse_entry_conf(content: &str) -> BootEntry {
    let mut entry = BootEntry::default();

    for raw in content.lines() {
        let Some(line) = raw.split('#').next().map(str::trim) else {
            continue;
        };
        if line.is_empty() {
            continue;
        }

        let Some((lhs, rhs)) = line.split_once(" is ") else {
            continue;
        };
        let key = lhs.trim();
        let val = rhs.trim();
        if val.is_empty() {
            continue;
        }

        match key {
            "title" => entry.title = Some(val.to_string()),
            "kernel" => entry.kernel = Some(normalize_uefi_path(val)),
            "initrd" => entry.initrd = Some(normalize_uefi_path(val)),
            "cmdline" => entry.cmdline = Some(val.to_string()),
            _ => {}
        }
    }

    entry
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MenuColor {
    Black,
    Blue,
    Green,
    Cyan,
    #[default]
    Red,
    Magenta,
    Brown,
    LightGray,
}

impl MenuColor {
    pub fn parse(val: &str) -> Option<Self> {
        match val.trim().to_ascii_lowercase().as_str() {
            "black" => Some(Self::Black),
            "blue" => Some(Self::Blue),
            "green" => Some(Self::Green),
            "cyan" => Some(Self::Cyan),
            "red" => Some(Self::Red),
            "magenta" => Some(Self::Magenta),
            "brown" | "yellow" => Some(Self::Brown),
            "lightgray" | "gray" | "grey" => Some(Self::LightGray),
            _ => None,
        }
    }
}
