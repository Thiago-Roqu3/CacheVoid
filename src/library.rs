use crate::{
    cache::{Entry, Kind},
    overview,
};
use serde::{Deserialize, Serialize};
use std::{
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
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
    #[default]
    #[serde(other)]
    System,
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
    pub appearance: Appearance,
    // Optimistic concurrency check for the local settings file. Never persisted.
    #[serde(skip)]
    pub(crate) revision: Option<String>,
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
pub(crate) const MAX_JSON: u64 = 8 * 1024 * 1024;
const ENVELOPE: &[u8] = b"TRT\x00DPAPI\x01";
fn purpose(path: &Path) -> io::Result<String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(io::ErrorKind::InvalidInput)?;
    Ok(format!("TR Tweaks/state/v1/{}", name.to_ascii_lowercase()))
}
fn read_json<T: serde::de::DeserializeOwned>(
    path: &Path,
    limit: u64,
    allow_legacy: bool,
) -> io::Result<T> {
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
    let limit = limit.min(MAX_JSON);
    let physical_limit = limit + (crate::protection::OVERHEAD + ENVELOPE.len()) as u64;
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > physical_limit
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(meta.len() as usize));
    file.take(physical_limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > physical_limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if let Some(payload) = bytes.strip_prefix(ENVELOPE) {
        let plain = crate::protection::open(payload, purpose(path)?.as_bytes(), limit as usize)?;
        return serde_json::from_slice(&plain).map_err(io::Error::other);
    }
    // Legacy JSON stays untouched on reads. Never retry a failed DPAPI operation as JSON.
    if !allow_legacy || bytes.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}
pub fn load_optional<T: serde::de::DeserializeOwned>(
    name: &str,
    limit: u64,
) -> io::Result<Option<T>> {
    load_record(name, limit, true)
}
/// New record types have never been saved in plaintext. No migration is needed.
pub(crate) fn load_protected_optional<T: serde::de::DeserializeOwned>(
    name: &str,
    limit: u64,
) -> io::Result<Option<T>> {
    load_record(name, limit, false)
}
fn load_record<T: serde::de::DeserializeOwned>(
    name: &str,
    limit: u64,
    allow_legacy: bool,
) -> io::Result<Option<T>> {
    match read_json(&data(name)?, limit, allow_legacy) {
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
    let plain = zeroize::Zeroizing::new(serde_json::to_vec(value)?);
    if plain.len() as u64 > MAX_JSON {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let sealed = crate::protection::seal(&plain, purpose(&path)?.as_bytes())?;
    drop(plain);
    let suffix = getrandom::u64().map_err(|_| io::ErrorKind::Other)?;
    let tmp = path.with_extension(format!("{suffix:016x}.tmp"));
    use io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(ENVELOPE)?;
        file.write_all(&sealed)?;
        file.sync_all()?;
        drop(file);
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
    const FILE: &'static str = "settings.json";
    fn digest(&self) -> io::Result<String> {
        let bytes = zeroize::Zeroizing::new(serde_json::to_vec(self)?);
        Ok(crate::sha256_hex(&bytes))
    }
    pub(crate) fn read_current() -> io::Result<Self> {
        let Some(mut prefs) = load_optional::<Self>(Self::FILE, MAX_JSON)? else {
            return Ok(Self::default());
        };
        prefs.revision = Some(prefs.digest()?);
        Ok(prefs)
    }
    // Cooperating instances cannot change exclusions while another window
    // is deleting files, or silently replace settings that could not be read.
    pub(crate) fn lock_current(&self) -> io::Result<fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        let guard = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .share_mode(0)
            .open(data("settings.lock")?)?;
        if Self::read_current()?.revision != self.revision {
            return Err(io::Error::other(crate::localized!(
                "As configurações mudaram. Reabra o TR Tweaks para carregar as exclusões atuais.",
                "Settings changed. Reopen TR Tweaks to load current exclusions.",
                "Los ajustes cambiaron. Vuelve a abrir TR Tweaks para cargar las exclusiones actuales."
            )));
        }
        Ok(guard)
    }
    pub(crate) fn persist(&mut self) -> io::Result<()> {
        let _guard = self.lock_current()?;
        let digest = self.digest()?;
        save(Self::FILE, self)?;
        self.revision = Some(digest);
        Ok(())
    }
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
    // Resolve folder aliases again at the point of deletion. Batch snapshots
    // are only valid while filtering the current scan or selection in the UI.
    pub fn protected(&self, path: &Path) -> bool {
        matches_exclusion(path, &self.apps, self.folders.iter().map(|p| norm(p)))
    }
    pub(crate) fn exclusions(&self) -> Exclusions<'_> {
        Exclusions {
            folders: self.folders.iter().map(|p| norm(p)).collect(),
            apps: &self.apps,
        }
    }
}
pub(crate) struct Exclusions<'a> {
    folders: Vec<PathBuf>,
    apps: &'a [String],
}
impl Exclusions<'_> {
    pub(crate) fn protected(&self, path: &Path) -> bool {
        matches_exclusion(path, self.apps, self.folders.iter())
    }
}
fn matches_exclusion(
    path: &Path,
    apps: &[String],
    mut folders: impl ExactSizeIterator<Item = impl AsRef<Path>>,
) -> bool {
    if !apps.is_empty() && apps.contains(&app_name(path)) {
        return true;
    }
    if folders.len() == 0 {
        return false;
    }
    let p = norm(path);
    folders.any(|f| p.starts_with(f.as_ref()) || f.as_ref().starts_with(&p))
}
#[test]
fn batch_matches_live_exclusions() {
    let dir = tempfile::tempdir().unwrap();
    let protected = dir.path().join("protected");
    fs::create_dir_all(protected.join("child")).unwrap();
    let prefs = Prefs {
        folders: vec![protected.clone()],
        ..Default::default()
    };
    let batch = prefs.exclusions();
    for path in [
        dir.path().to_owned(),
        protected.clone(),
        protected.join("child"),
        dir.path().join("protected2"),
    ] {
        assert_eq!(prefs.protected(&path), batch.protected(&path));
    }
}
#[test]
#[ignore = "Timing comparison on local temporary directories"]
fn local_exclusion_timing() {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..256)
        .map(|i| dir.path().join(format!("entry-{i}")))
        .collect();
    for path in &paths {
        fs::create_dir(path).unwrap()
    }
    let prefs = Prefs {
        folders: paths[..12].to_vec(),
        ..Default::default()
    };
    let mut live = Vec::new();
    let mut batch = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        let expected: Vec<_> = paths.iter().map(|p| prefs.protected(p)).collect();
        live.push(start.elapsed());
        let start = Instant::now();
        let index = prefs.exclusions();
        let actual: Vec<_> = paths.iter().map(|p| index.protected(p)).collect();
        batch.push(start.elapsed());
        assert_eq!(actual, expected);
        assert_eq!(actual.iter().filter(|&&v| v).count(), 12);
    }
    live.sort();
    batch.sort();
    println!(
        "median of 7 runs, 256 entries and 12 exclusions: live={:?}, batch={:?}",
        live[3], batch[3]
    );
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
    assert!(read_json::<Prefs>(&path, 2, true).is_ok());
    assert!(read_json::<Prefs>(&path, 1, true).is_err());
    fs::write(&path, b"{").unwrap();
    assert!(read_json::<Prefs>(&path, MAX_JSON, true).is_err());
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
fn encrypted_saves_are_scoped_bounded_and_legacy_compatible() {
    let file = "pref-test.json";
    let path = data(file).unwrap();
    fs::write(&path, br#""legacy""#).unwrap();
    assert_eq!(load::<String>(file).unwrap(), "legacy");
    let secret = "not-for-plaintext-storage";
    save(file, &secret).unwrap();
    let mut sealed = fs::read(&path).unwrap();
    assert!(sealed.starts_with(ENVELOPE));
    assert!(
        !sealed
            .windows(secret.len())
            .any(|buf| buf == secret.as_bytes())
    );
    assert_eq!(load::<String>(file).unwrap(), secret);
    assert!(load_optional::<String>(file, secret.len() as u64).is_err());
    fs::write(data("other-test.json").unwrap(), &sealed).unwrap();
    assert!(load::<String>("other-test.json").is_err());
    sealed.truncate(sealed.len() / 2);
    fs::write(&path, &sealed).unwrap();
    assert!(load_optional::<String>(file, MAX_JSON).is_err());
    assert_eq!(fs::read(&path).unwrap(), sealed);
    save(file, &true).unwrap();
    assert!(load_optional::<bool>(file, 4).unwrap().unwrap());
}

#[test]
fn stale_or_unreadable_settings_block_writes_and_cleanup() {
    let mut first = Prefs::read_current().unwrap();
    let mut other = Prefs::read_current().unwrap();
    first.apps.push("Protected".to_owned());
    first.persist().unwrap();
    assert!(other.persist().is_err());
    assert!(other.lock_current().is_err());
    let lock = first.lock_current().unwrap();
    let mut second = Prefs::read_current().unwrap();
    assert!(second.persist().is_err());
    drop(lock);
    second.appearance = Appearance::Dark;
    second.persist().unwrap();
    assert_eq!(Prefs::read_current().unwrap().apps, ["Protected"]);
    assert!(first.persist().is_err());
    let path = data(Prefs::FILE).unwrap();
    let unreadable = [ENVELOPE, b"incomplete"].concat();
    fs::write(&path, &unreadable).unwrap();
    assert!(Prefs::read_current().is_err());
    assert!(second.lock_current().is_err());
    assert!(Prefs::default().persist().is_err());
    assert_eq!(fs::read(path).unwrap(), unreadable);
}
