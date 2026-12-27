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
            Self::Balanced => crate::l10n::t("Padrão"),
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
    pub language: u8,
    pub reduced_motion: bool,
}
// A test must never create a profile that masks data waiting to be migrated.
#[cfg(test)]
fn local_app_data() -> io::Result<PathBuf> {
    thread_local! {
        static PROFILE: tempfile::TempDir = tempfile::tempdir().expect("temporary test profile");
    }
    Ok(PROFILE.with(|profile| profile.path().to_owned()))
}

#[cfg(not(test))]
fn local_app_data() -> io::Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Perfil indisponível"))
}

pub(crate) fn prepare_data() -> io::Result<()> {
    migrate_data(&local_app_data()?)
}

fn migrate_data(parent: &Path) -> io::Result<()> {
    let old = parent.join("CacheVoid");
    let new = parent.join(crate::APP_NAME);
    if new.try_exists()? {
        if !crate::cache::checked(&new)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }
        // An existing profile always wins. Never merge conflicting backups.
        return Ok(());
    }
    if !old.try_exists()? {
        return Ok(());
    }
    if !crate::cache::checked(&old)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    // One same-volume rename keeps the settings, exclusions and undo records together.
    fs::rename(old, new)
}

pub fn data(name: &str) -> io::Result<PathBuf> {
    local_file(&local_app_data()?.join(crate::APP_NAME), name)
}

#[test]
fn migrate_existing_profile_once_without_overwriting() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("CacheVoid");
    let new = tmp.path().join(crate::APP_NAME);
    fs::create_dir(&old).unwrap();
    fs::write(old.join("settings.json"), b"user").unwrap();
    fs::write(old.join("history.tsv"), b"old").unwrap();
    migrate_data(tmp.path()).unwrap();
    assert!(!old.exists());
    assert_eq!(fs::read(new.join("history.tsv")).unwrap(), b"old");
    fs::create_dir(&old).unwrap();
    fs::write(old.join("settings.json"), b"other").unwrap();
    migrate_data(tmp.path()).unwrap();
    assert_eq!(fs::read(new.join("settings.json")).unwrap(), b"user");
    assert_eq!(fs::read(old.join("settings.json")).unwrap(), b"other");
}
fn local_file(root: &Path, name: &str) -> io::Result<PathBuf> {
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with('.')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(root)?;
    if !crate::cache::checked(root)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let path = root.join(name);
    match crate::cache::checked(&path) {
        Ok(m) if m.is_file() => Ok(path),
        Ok(_) => Err(io::ErrorKind::InvalidInput.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(e),
    }
}
const MAX_JSON: u64 = 8 * 1024 * 1024;
fn read_json<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> io::Result<T> {
    use std::{
        io::Read,
        os::windows::fs::{MetadataExt, OpenOptionsExt},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > limit
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}
pub fn load_optional<T: serde::de::DeserializeOwned>(
    name: &str,
    limit: u64,
) -> io::Result<Option<T>> {
    match read_json(&data(name)?, limit) {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn load<T: serde::de::DeserializeOwned + Default>(name: &str) -> io::Result<T> {
    Ok(load_optional(name, MAX_JSON)?.unwrap_or_default())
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
        if writer.get_ref().metadata()?.len() > MAX_JSON {
            return Err(io::ErrorKind::InvalidData.into());
        }
        writer.get_ref().sync_all()?;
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
fn local_data_is_bounded_and_confined() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "",
        ".",
        "..",
        "../settings.json",
        r"C:\settings.json",
        "a:stream",
        "a.",
    ] {
        assert!(local_file(dir.path(), name).is_err());
    }
    let path = local_file(dir.path(), "settings.json").unwrap();
    fs::write(&path, b"{}").unwrap();
    assert!(read_json::<Prefs>(&path, 2).is_ok());
    assert!(read_json::<Prefs>(&path, 1).is_err());
    fs::write(&path, b"{").unwrap();
    assert!(read_json::<Prefs>(&path, MAX_JSON).is_err());
    fs::create_dir(dir.path().join("reports.json")).unwrap();
    assert!(local_file(dir.path(), "reports.json").is_err());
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
