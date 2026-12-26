use super::{Scope, cache};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Overview {
    pub drive: usize,
    pub volumes: Vec<(PathBuf, u64, u64)>,
    pub history: Vec<Sample>,
    pub last: Option<(String, u64)>,
    pub apps: Vec<(String, u64)>,
    pub available: u64,
    pub candidates: Vec<usize>,
    pub save_failed: bool,
}
pub struct Sample {
    pub when: String,
    pub drive: String,
    pub free: u64,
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

fn file() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Perfil indisponível"))?
        .join("CacheVoid");
    fs::create_dir_all(&root)?;
    Ok(root.join("history.tsv"))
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
    pub fn refresh(&mut self, disks: &[PathBuf]) {
        self.volumes = disks
            .iter()
            .filter_map(|d| cache::space(d).map(|(free, total)| (d.clone(), free, total)))
            .collect();
        if self.drive >= self.volumes.len() {
            self.drive = 0;
        }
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
    fn decode(&mut self, text: &str) {
        for line in text.lines() {
            let mut fields = line.split('\t');
            if let (Some(key), Some(date), Some(n)) = (fields.next(), fields.next(), fields.next())
                && let Ok(value) = n.parse()
            {
                if key == "clean" {
                    self.last = Some((date.to_owned(), value));
                } else if key.len() == 3 {
                    self.history.push(Sample {
                        when: date.into(),
                        drive: key.into(),
                        free: value,
                    });
                }
            }
        }
    }
    pub fn load(&mut self) {
        if let Ok(text) = file().and_then(fs::read_to_string) {
            self.decode(&text)
        }
    }
    pub fn record(&mut self, cleaned: Option<u64>) {
        let when = now();
        if let Some(bytes) = cleaned {
            self.last = Some((when.clone(), bytes));
        }
        for (drive, free, _) in &self.volumes {
            let label = drive.display().to_string();
            self.history.push(Sample {
                when: when.clone(),
                drive: label,
                free: *free,
            });
        }
        let mut text = String::new();
        if let Some((date, n)) = &self.last {
            text.push_str(&format!("clean\t{date}\t{n}\n"))
        }
        let n = self.history.len().saturating_sub(180);
        self.history.drain(..n);
        for s in &self.history {
            text.push_str(&format!("{}\t{}\t{}\n", s.drive, s.when, s.free))
        }
        self.save_failed = file().and_then(|f| fs::write(f, text)).is_err();
    }
}
pub fn full(scope: &Scope) -> bool {
    matches!(scope, Scope::Home | Scope::All)
}

#[test]
fn history_skips_invalid_data() {
    let mut overview = Overview::default();
    overview.decode("clean\t26/12/2026 10:00\t42\nC:\\\t26/12/2026 10:00\t2048\nbroken\n");
    assert_eq!(overview.last.unwrap().1, 42);
    assert_eq!(overview.history[0].free, 2048);
}
