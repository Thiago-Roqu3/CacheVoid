use crate::{
    cache::{Entry, Kind},
    overview,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Profile {
    Quick,
    #[default]
    Balanced,
    Deep,
    Custom,
}
impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick => crate::l10n::t("Rápida"),
            Self::Balanced => crate::l10n::t("Equilibrada"),
            Self::Deep => crate::l10n::t("Profunda"),
            Self::Custom => crate::l10n::t("Personalizada"),
        }
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub profile: Profile,
    pub categories: Vec<String>,
    pub folders: Vec<PathBuf>,
    pub apps: Vec<String>,
    pub guard: bool,
    pub low_gb: u32,
    pub growth_mb: u32,
    pub days: u32,
    pub last_run: u64,
    pub quiet: bool,
    pub startup: bool,
    pub pause_games: bool,
    pub on_close: String,
    pub language: u8,
    pub updates: bool,
    pub reduced_motion: bool,
}
pub fn data(name: &str) -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Perfil indisponível"))?
        .join("CacheVoid");
    fs::create_dir_all(&root)?;
    Ok(root.join(name))
}
pub fn load<T: serde::de::DeserializeOwned + Default>(name: &str) -> io::Result<T> {
    match fs::read(data(name)?) {
        Ok(b) => serde_json::from_slice(&b).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}
pub fn save<T: Serialize>(name: &str, value: &T) -> io::Result<()> {
    let path = data(name)?;
    let tmp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    use io::Write;
    let file = fs::File::create_new(&tmp)?;
    let result = (|| {
        let mut writer = io::BufWriter::new(file);
        serde_json::to_writer(&mut writer, value).map_err(io::Error::other)?;
        writer.flush()?;
        drop(writer);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
fn norm(p: &Path) -> PathBuf {
    let canonical = p.canonicalize().unwrap_or_else(|_| p.to_owned());
    PathBuf::from(
        canonical
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('/', "\\")
            .to_lowercase(),
    )
}
pub fn app_name(path: &Path) -> String {
    overview::owner(path).unwrap_or_else(|| "Outros".into())
}
impl Prefs {
    pub fn profile_matches(&self, e: &Entry) -> bool {
        if !e.kind.bulk() {
            return false;
        }
        match self.profile {
            Profile::Quick => matches!(e.kind, Kind::Web | Kind::Temporary),
            Profile::Balanced => !matches!(e.kind, Kind::Dev),
            Profile::Deep => true,
            Profile::Custom => self.categories.iter().any(|k| k == e.kind.label()),
        }
    }
    pub fn protected(&self, path: &Path) -> bool {
        if !self.apps.is_empty() && self.apps.contains(&app_name(path)) {
            return true;
        }
        if self.folders.is_empty() {
            return false;
        }
        let p = norm(path);
        self.folders.iter().any(|f| {
            let f = norm(f);
            p.starts_with(&f) || f.starts_with(&p)
        })
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Receipt {
    pub date: String,
    pub count: usize,
    pub failed: usize,
    pub bytes: u64,
    pub by_drive: BTreeMap<String, (u64, u64)>,
    pub groups: BTreeMap<String, u64>,
    #[serde(default)]
    pub profile: String,
}
impl Receipt {
    pub fn measured(
        items: &[Entry],
        failed: usize,
        before: &[(PathBuf, u64, u64)],
        after: &[(PathBuf, u64, u64)],
        profile: String,
    ) -> Self {
        let mut result = Self {
            date: overview::now(),
            count: items.len(),
            failed,
            profile,
            ..Default::default()
        };
        for entry in items {
            *result.groups.entry(app_name(&entry.path)).or_default() += entry.bytes;
            result.bytes += entry.bytes;
        }
        for (drive, old, _) in before {
            if let Some((_, free, _)) = after.iter().find(|(p, _, _)| p == drive) {
                result
                    .by_drive
                    .insert(drive.display().to_string(), (*old, *free));
            }
        }
        result
    }
}
#[test]
fn exclusion_in_both_directions() {
    let mut p = Prefs::default();
    p.folders.push("C:/Folder/Archive".into());
    for f in ["C:/folder", "C:/FOLDER/archive/a"] {
        assert!(p.protected(Path::new(f)))
    }
    assert!(!p.protected(Path::new("C:/folder/archive2")));
}
#[test]
fn report_keeps_negative_variation() {
    let r = Receipt::measured(
        &[],
        1,
        &[("C:/".into(), 77, 100)],
        &[("C:/".into(), 20, 100)],
        String::new(),
    );
    assert_eq!(r.by_drive["C:/"], (77, 20));
}
