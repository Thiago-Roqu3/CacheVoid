use super::cache;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Overview {
    pub drive: usize,
    pub volumes: Vec<(PathBuf, u64, u64)>,
    pub apps: Vec<(String, u64)>,
    pub available: u64,
    pub candidates: Vec<usize>,
}

pub fn now() -> String {
    // GetLocalTime fills the entire SYSTEMTIME structure.
    let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}",
        t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute
    )
}

pub fn owner(p: &Path) -> Option<String> {
    if let Some(name) = cache::ide::name(p) {
        return Some(name.into());
    }
    let parts: Vec<_> = p.iter().filter_map(|s| s.to_str()).collect();
    for (i, name) in parts.iter().enumerate() {
        let app = match *name {
            ".gradle" => "Gradle",
            ".cargo" => "Cargo",
            "steamapps" => "Steam",
            "BraveSoftware" => "Brave",
            "Google" if parts.get(i + 1) == Some(&"Chrome") => "Chrome",
            "Microsoft" if parts.get(i + 1) == Some(&"Edge") => "Edge",
            "Microsoft" if parts.get(i + 1) == Some(&"Windows") => "Windows",
            "D3DSCache" => "DirectX",
            "Mozilla" => "Firefox",
            "npm-cache" => "npm",
            "pnpm-cache" => "pnpm",
            _ => continue,
        };
        return Some(app.into());
    }
    parts
        .windows(3)
        .find(|w| w[0] == "AppData" && matches!(w[1], "Local" | "Roaming" | "LocalLow"))
        .map(|w| w[2])
        .filter(|n| !matches!(*n, "Temp" | "Packages" | "Programs" | "cache" | "Cache"))
        .map(str::to_owned)
}

impl Overview {
    pub fn selected(&self) -> Option<&PathBuf> {
        self.volumes.get(self.drive).map(|(path, _, _)| path)
    }
    pub fn refresh(&mut self, disks: &[PathBuf]) {
        let selected = self.selected().cloned();
        self.volumes = disks
            .iter()
            .filter_map(|d| cache::space(d).map(|(free, total)| (d.clone(), free, total)))
            .collect();
        self.drive = self
            .volumes
            .iter()
            .position(|(root, _, _)| Some(root) == selected.as_ref())
            .unwrap_or(0);
    }
    pub fn aggregate(&mut self, rows: &[(cache::Entry, bool)]) {
        let mut groups = HashMap::new();
        self.available = 0;
        self.candidates.clear();
        let check = cache::activity_check().ok();
        for (i, (entry, _)) in rows.iter().enumerate() {
            if !entry.kind.bulk() {
                continue;
            }
            if check.as_ref().is_some_and(|f| f(entry).is_ok()) {
                self.available += entry.bytes;
                self.candidates.push(i);
            }
            if let Some(app) = owner(&entry.path) {
                *groups.entry(app).or_insert(0u64) += entry.bytes;
            }
        }
        self.apps = groups.into_iter().collect();
        self.apps.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    }
}
