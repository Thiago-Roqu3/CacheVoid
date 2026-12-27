#[path = "temporary.rs"]
mod temporary;
use std::{
    collections::HashSet,
    fs,
    io::{Error, Result},
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub bytes: u64,
    stamp: u64,
    pub kind: Kind,
    file: bool,
}

pub(crate) mod ide;
pub(crate) fn checked(p: &Path) -> Result<fs::Metadata> {
    valid_metadata(p, fs::symlink_metadata(p)?)
}
fn valid_metadata(p: &Path, m: fs::Metadata) -> Result<fs::Metadata> {
    let link = {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    };
    if link || !(m.is_dir() || m.is_file()) {
        return Err(Error::other(format!("Caminho inseguro {}", p.display())));
    }
    Ok(m)
}
// Read one native snapshot per cleanup. No console programs or localized CSV.
type Processes = HashSet<String>;
pub(crate) fn processes() -> Result<Processes> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::{
        Foundation::{ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    // The returned handle belongs to this caller. OwnedHandle closes it on every exit.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(Error::last_os_error());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // The snapshot stays live and entry has the size expected by the W APIs.
    if unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } == 0 {
        return Err(Error::last_os_error());
    }
    let mut names = Processes::new();
    loop {
        let name = entry
            .szExeFile
            .split(|&c| c == 0)
            .next()
            .unwrap_or_default();
        let exe = String::from_utf16_lossy(name).to_ascii_lowercase();
        if let Some(stem) = exe.strip_suffix(".exe") {
            names.insert(stem.to_owned());
        }
        if unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } == 0 {
            let error = Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                break;
            }
            return Err(error);
        }
    }
    Ok(names)
}

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

pub fn disks() -> Result<Vec<PathBuf>> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    // Each drive root is a null-terminated UTF-16 string.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(Error::last_os_error());
    }
    Ok(('A'..='Z')
        .enumerate()
        .filter_map(|(i, c)| {
            if mask & (1 << i) == 0 {
                return None;
            }
            let path = format!("{c}:\\");
            let wide: Vec<_> = path.encode_utf16().chain([0]).collect();
            matches!(unsafe { GetDriveTypeW(wide.as_ptr()) }, 2 | 3 | 6).then(|| path.into())
        })
        .collect())
}
pub(crate) fn protected(p: &Path) -> bool {
    let n = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    protected_name(p, &n)
}
fn protected_name(p: &Path, n: &str) -> bool {
    if n == "windows" && p.ends_with("AppData/Local/Microsoft/Windows") {
        return false;
    }
    matches!(
        n,
        "$recycle.bin"
            | "system volume information"
            | "windows"
            | "package cache"
            | "windowsapps"
            | "windows installer"
            | "winsxs"
            | "installer"
            | "driverstore"
            | "saved games"
            | "savegames"
            | "saves"
            | "userdata"
            | "screenshots"
            | "config"
            | "backups"
            | "backup"
            | "filehistory"
            | "recovery"
            | "trash"
            | ".trash"
            | ".git"
            | "src"
            | "localhistory"
            | ".svn"
    ) || n.starts_with(".trash-")
        || n.starts_with("trtweaks-build-")
        || n.starts_with("cachevoid-build-")
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Recent,
    Temporary,
    Diagnostics,
    Graphics,
    Shaders,
    Web,
    Dev,
    Windows,
    Review,
}
impl Kind {
    pub fn bulk(self) -> bool {
        !matches!(
            self,
            Self::Review | Self::Diagnostics | Self::Recent | Self::Shaders
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Recent => "Temporários recentes",
            Self::Temporary => "Temporários",
            Self::Diagnostics => "Resíduos antigos",
            Self::Graphics => "Gráficos e jogos",
            Self::Shaders => "Shaders · individual",
            Self::Web => "Aplicativos e web",
            Self::Dev => "Desenvolvimento",
            Self::Windows => "Windows",
            Self::Review => "Revisão manual",
        }
    }
}
fn classify(p: &Path, file: bool) -> Option<Kind> {
    use Kind::*;
    let n = p.file_name()?.to_string_lossy().to_ascii_lowercase();
    if file {
        if let Some(kind) = temporary::classify(p, &n) {
            return Some(kind);
        }
        if n.ends_with(".pyc") || n.ends_with(".cache") || n == "thumbs.db" {
            return Some(Review);
        }
        if (n.starts_with("thumbcache_") || n.starts_with("iconcache_"))
            && n.ends_with(".db")
            && p.parent()?.ends_with("Microsoft/Windows/Explorer")
        {
            return Some(Windows);
        }
        return None;
    }
    let parent = p
        .parent()?
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let key = parent.to_ascii_lowercase();
    classify_dir(p, &n, &key)
}
fn classify_dir(p: &Path, n: &str, key: &str) -> Option<Kind> {
    use Kind::*;
    let kind = match n {
        _ if ide::known(p, n) => Dev,
        "pnpm-cache" if key == "local" => Dev,
        "librarycache"
            if key == "appcache"
                && p.parent()?
                    .parent()?
                    .file_name()?
                    .eq_ignore_ascii_case("steam") =>
        {
            Graphics
        }
        "component_crx_cache" if p.join("metadata.json").is_file() => Web,
        "browsercache" if key == "eosoverlay" => return None,
        "trtweaks" | "tr tweaks" | "cachevoid" | "localcache" | "cachestorage" | "appcache"
        | "application cache" | "package cache" | "cache_storage" => return None,

        "shadercache" if key == "steamapps" => Shaders,
        "dxcache" | "glcache" | "computecache" | "dxccache" | "vulkan_cache" | "dxcscache"
            if matches!(key, "nvidia" | "amd" | "intel" | "nvidia corporation") =>
        {
            Shaders
        }
        "d3dscache" if key == "local" => Shaders,
        "gpucache" | "grshadercache" | "graphitedawncache" | "dawncache" | "dawngraphitecache"
        | "dawnwebgpucache" | "shadercache"
            if p.join("index").is_file() =>
        {
            Graphics
        }
        "cache" if p.join("Cache_Data/index").is_file() => Web,
        "cache_data" if key == "cache" && p.join("index").is_file() => Web,
        "code cache" if p.join("js/index").is_file() || p.join("wasm/index").is_file() => Web,
        "cache2" if p.join("entries").is_dir() => Web,
        "entries" if key == "cache2" => Web,
        "httpcache" if key == "spotify" => Web,
        "cef_cache" | "htmlcache" | "webcache" | "webcache_4430" | "webcache_4147" => Review,
        "_cacache" | "_npx" if key == "npm-cache" => Dev,
        "npm-cache" => return None,
        "dists" if p.ends_with(".gradle/wrapper/dists") => Dev,
        "caches" if key == ".gradle" => Dev,
        "cache" if key == "pip" || p.ends_with(".cargo/registry/cache") => Dev,
        "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" | ".parcel-cache" => Dev,
        ".vite" if key == "node_modules" => Dev,
        "cache" if matches!(key, ".next" | ".nuxt" | ".angular") => Dev,
        ".cache" if key == "node_modules" => Dev,
        ".cache" => return None,
        "vulkan" | "dx11" | "dx12" if key == "shadercache" => Shaders,
        _ if (n.ends_with("cache")
            || n.ends_with("caches")
            || n.strip_prefix("cache").is_some_and(|suffix| {
                let digits = suffix.trim_start_matches(['-', '_', ' ']);
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
            }))
            && !p.join("CacheVoid.exe").is_file()
            && !p.join("TRTweaks.exe").is_file()
            && ![
                "Cargo.toml",
                "package.json",
                "pyproject.toml",
                "pom.xml",
                "settings.gradle",
                "settings.gradle.kts",
                ".git",
            ]
            .iter()
            .any(|name| p.join(name).exists()) =>
        {
            Review
        }
        _ => return None,
    };
    Some(kind)
}
pub(crate) fn inspect(path: &Path, stop: &AtomicBool) -> Result<Entry> {
    inventory(path, stop, None)
}
fn is_shader(p: &Path) -> bool {
    let Some(n) = p.file_name() else { return false };
    [
        "shadercache",
        "grshadercache",
        "d3dscache",
        "dxcache",
        "glcache",
        "computecache",
        "dxccache",
        "vulkan_cache",
        "dxcscache",
        "dawncache",
        "graphitedawncache",
        "dawngraphitecache",
        "dawnwebgpucache",
    ]
    .iter()
    .any(|name| n.eq_ignore_ascii_case(name))
}
fn inventory(path: &Path, stop: &AtomicBool, mut files: Option<&mut Inventory>) -> Result<Entry> {
    let file = checked(path)?.is_file();
    let mut kind = classify(path, file).ok_or_else(|| Error::other("Item não reconhecido"))?;
    if path.ancestors().any(is_shader) {
        kind = Kind::Shaders;
    }
    let mut stamp = DefaultHasher::new();
    let mut bytes = 0;
    for item in WalkDir::new(path)
        .follow_root_links(false)
        .sort_by_file_name()
    {
        if stop.load(Ordering::Relaxed) {
            return Err(Error::other("Cancelado"));
        }
        let item = item?;
        let p = item.path();
        if item.file_type().is_dir() && protected(p) {
            return Err(Error::other("Pasta protegida"));
        }
        // A larger cache or temporary file can also belong to a shader directory.
        if kind != Kind::Shaders && item.file_type().is_dir() && is_shader(p) {
            kind = Kind::Shaders;
        }
        // WalkDir already has metadata from Windows directory enumeration.
        // Reopen every path when validating a confirmed inventory.
        let (len, modified, created, dir) = if files.is_some() || item.file_type().is_dir() {
            let m = checked(p)?;
            let fields = (m.len(), m.modified()?, m.created()?, m.is_dir());
            if let Some(list) = files.as_mut() {
                list.push((p.to_owned(), m));
            }
            fields
        } else {
            use walkdir::os::windows::MetadataExt;
            let m = item.metadata()?;
            if m.file_attributes() & 0x400 != 0 || !m.is_file() {
                return Err(Error::other(format!("Caminho inseguro {}", p.display())));
            }
            (m.len(), m.modified()?, m.created()?, false)
        };
        if !dir {
            if !file && kind.bulk() {
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if matches!(
                    temporary::classify(p, &name),
                    Some(Kind::Recent | Kind::Diagnostics)
                ) {
                    kind = Kind::Review;
                }
            }
            bytes += len
        }
        p.hash(&mut stamp);
        len.hash(&mut stamp);
        modified.hash(&mut stamp);
        created.hash(&mut stamp);
        dir.hash(&mut stamp);
    }
    Ok(Entry {
        path: path.into(),
        bytes,
        stamp: stamp.finish(),
        file,
        kind,
    })
}
#[derive(Default)]
pub struct Report {
    pub items: Vec<Entry>,
    pub skipped: usize,
    pub errors: Vec<String>,
}
pub fn scan(roots: &[PathBuf], stop: &AtomicBool) -> Result<Report> {
    if roots.len() < 2 {
        return scan_mode(roots, stop, false);
    }
    // Overlap independent drives without opening a thread per directory.
    let (left, right) = roots.split_at(roots.len().div_ceil(2));
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| scan_mode(left, stop, false));
        let mut report = scan_mode(right, stop, false)?;
        let other = handle
            .join()
            .map_err(|_| Error::other("Falha ao consultar o disco"))??;
        report.items.extend(other.items);
        report.skipped += other.skipped;
        report.items.sort_by_key(|e| std::cmp::Reverse(e.bytes));
        Ok(report)
    })
}
pub fn app_files(stop: &AtomicBool) -> Result<Report> {
    let mut roots = vec![browser_base()?];
    if let Some(home) = std::env::var_os("APPDATA") {
        roots.push(home.into())
    }
    roots.push(std::env::temp_dir());
    roots.retain(|p| p.is_absolute() && p.is_dir());
    roots.sort();
    roots.dedup();
    let mut unique = Vec::<PathBuf>::new();
    for root in roots {
        if !unique.iter().any(|p| root.starts_with(p)) {
            unique.push(root)
        }
    }
    scan_mode(&unique, stop, true)
}
// Skip constructing full paths for unrelated files. Keep these suffixes
// in sync with classify and temporary::classify.
fn candidate_file(name: &std::ffi::OsStr, only_temp: bool) -> bool {
    let bytes = name.as_encoded_bytes();
    let Some(dot) = bytes.iter().rposition(|b| *b == b'.') else {
        return false;
    };
    let ext = &bytes[dot + 1..];
    let matches = |suffix: &&[u8]| ext.eq_ignore_ascii_case(suffix);
    const TEMP: &[&[u8]] = &[b"tmp", b"temp", b"dmp", b"mdmp", b"old", b"1", b"gz"];
    const OTHER: &[&[u8]] = &[b"pyc", b"cache", b"db"];
    TEMP.iter().any(matches) || (!only_temp && OTHER.iter().any(matches))
}
fn scan_mode(roots: &[PathBuf], stop: &AtomicBool, only_temp: bool) -> Result<Report> {
    if roots.is_empty() {
        return Err(Error::other("Nenhum disco local detectado"));
    }
    let mut report = Report::default();
    for root in roots {
        if root
            .ancestors()
            .any(|p| protected(p) || checked(p).is_err())
        {
            report.skipped += 1;
            continue;
        }
        // Windows directory enumeration already supplies the attributes. Reject
        // reparse points before descending, including mounted volumes and junctions.
        let mut pending = vec![root.clone()];
        while let Some(folder) = pending.pop() {
            if stop.load(Ordering::Relaxed) {
                return Err(Error::other("Busca cancelada"));
            }
            let Ok(entries) = fs::read_dir(&folder) else {
                report.skipped += 1;
                continue;
            };
            let parent_name = folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            for result in entries {
                if stop.load(Ordering::Relaxed) {
                    return Err(Error::other("Busca cancelada"));
                }
                let Ok(item) = result else {
                    report.skipped += 1;
                    continue;
                };
                let Ok(meta) = item.metadata() else {
                    report.skipped += 1;
                    continue;
                };
                let dir = meta.is_dir();
                if !dir && !candidate_file(&item.file_name(), only_temp) {
                    continue;
                }
                let path = item.path();
                let p = path.as_path();
                if valid_metadata(p, meta).is_err() {
                    continue;
                }
                let kind = if dir {
                    let name = p
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if protected_name(p, &name) {
                        continue;
                    }
                    if only_temp {
                        None
                    } else {
                        classify_dir(p, &name, &parent_name)
                    }
                } else {
                    classify(p, true)
                };
                if kind.is_some_and(|kind| {
                    !only_temp || matches!(kind, Kind::Temporary | Kind::Diagnostics | Kind::Recent)
                }) {
                    match inspect(p, stop) {
                        Ok(entry) => {
                            if entry.bytes > 0
                                || matches!(entry.kind, Kind::Recent | Kind::Temporary)
                            {
                                report.items.push(entry)
                            }
                            continue;
                        }
                        Err(_) => report.skipped += 1,
                    }
                }
                if dir {
                    pending.push(path)
                }
            }
        }
    }
    report.items.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    Ok(report)
}
type Inventory = Vec<(PathBuf, fs::Metadata)>;
fn validate(roots: &[PathBuf], entry: &Entry) -> Result<Inventory> {
    let p = &entry.path;
    let root = roots
        .iter()
        .filter(|r| p.starts_with(r))
        .max_by_key(|r| r.components().count())
        .ok_or_else(|| Error::other("Disco indisponível"))?;
    if root == p || classify(p, entry.file).is_none() || p.ancestors().any(protected) {
        return Err(Error::other("Seleção inválida"));
    }
    for dir in p.ancestors().take_while(|d| d != root) {
        checked(dir)?;
    }
    let mut files = Vec::new();
    if inventory(p, &AtomicBool::new(false), Some(&mut files))? != *entry {
        return Err(Error::other(format!(
            "Pasta alterada. Analise novamente. {}",
            p.display()
        )));
    }
    Ok(files)
}
// WalkDir yields parents before children. Keep only the active branch open
// and dispose each directory by its original handle after its children.
fn remove_inventory(files: Inventory) -> Result<()> {
    let mut parents: Vec<(PathBuf, fs::File)> = Vec::new();
    for (path, meta) in files {
        while parents.last().is_some_and(|(p, _)| !path.starts_with(p)) {
            temporary::dispose(parents.pop().unwrap().1)?;
        }
        if meta.is_dir() {
            let handle = temporary::open_directory(&path, &meta)?;
            parents.push((path, handle));
        } else {
            temporary::remove_file(&path, &meta)
                .map_err(|err| crate::locks::describe(&path, err))?;
        }
    }
    for (_, handle) in parents.into_iter().rev() {
        temporary::dispose(handle)?;
    }
    Ok(())
}
fn browser_base() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    base.filter(|p| p.is_absolute())
        .ok_or_else(|| Error::other("Perfil indisponível"))
}
fn browsers() -> [(&'static str, &'static str); 5] {
    [
        ("Google/Chrome/User Data", "chrome"),
        ("Microsoft/Edge/User Data", "msedge"),
        ("BraveSoftware/Brave-Browser/User Data", "brave"),
        ("Vivaldi/User Data", "vivaldi"),
        ("Mozilla/Firefox/Profiles", "firefox"),
    ]
}
pub fn browser_scan(stop: &AtomicBool) -> Result<Report> {
    let base = browser_base()?;
    let mut report = Report::default();
    for (dir, app) in browsers() {
        let path = base.join(dir);
        if !path.try_exists()? {
            continue;
        }
        for item in fs::read_dir(path)? {
            let item = item?;
            let name = item.file_name().to_string_lossy().to_string();
            if !item.file_type()?.is_dir() {
                continue;
            }
            let names: &[&str] = if app == "firefox" {
                &["cache2"]
            } else if name == "Default"
                || name
                    .strip_prefix("Profile ")
                    .is_some_and(|s| s.parse::<u32>().is_ok())
            {
                &["Cache", "Code Cache", "GPUCache"]
            } else {
                continue;
            };
            for name in names {
                let p = item.path().join(name);
                if p.is_dir() {
                    match inspect(&p, stop) {
                        Ok(e) => report.items.push(e),
                        Err(_) => report.skipped += 1,
                    }
                }
            }
        }
    }
    Ok(report)
}
fn browser_open(p: &Path, base: &Path, tasks: &Processes) -> bool {
    browsers()
        .iter()
        .any(|(dir, app)| p.starts_with(base.join(dir)) && tasks.contains(*app))
}
pub(crate) fn activity_check() -> Result<impl Fn(&Entry) -> Result<()> + Sync> {
    activity_for(processes()?)
}
fn activity_for(tasks: Processes) -> Result<impl Fn(&Entry) -> Result<()> + Sync> {
    let base = browser_base()?;
    let active_tools: Vec<_> = dev_paths()?
        .into_iter()
        .filter_map(|(path, apps)| apps.iter().any(|app| tasks.contains(*app)).then_some(path))
        .collect();
    let steam = tasks.contains("steam");
    Ok(move |e: &Entry| -> Result<()> {
        if ide::busy(&e.path, &tasks) {
            return Err(Error::other("Feche a IDE antes de limpar."));
        }
        if active_tools
            .iter()
            .any(|path| e.path.starts_with(path) || path.starts_with(&e.path))
        {
            return Err(Error::other(crate::l10n::t(
                "Ferramenta em uso. Feche-a e tente novamente.",
            )));
        }
        if e.path.components().any(|c| {
            c.as_os_str().eq_ignore_ascii_case("steam")
                || c.as_os_str().eq_ignore_ascii_case("steamapps")
        }) && steam
        {
            return Err(Error::other(crate::l10n::t(
                "Feche o Steam antes de limpar.",
            )));
        }
        if browser_open(&e.path, &base, &tasks) {
            return Err(Error::other(crate::l10n::t(
                "Navegador aberto. Feche-o antes de limpar.",
            )));
        }
        Ok(())
    })
}
#[cfg(test)]
pub fn clean(selected: &[Entry]) -> Result<Report> {
    clean_with(selected, &crate::library::Prefs::default())
}
pub fn clean_with(selected: &[Entry], prefs: &crate::library::Prefs) -> Result<Report> {
    clean_checked(selected, prefs, activity_check()?)
}
fn clean_checked(
    selected: &[Entry],
    prefs: &crate::library::Prefs,
    check: impl Fn(&Entry) -> Result<()> + Sync,
) -> Result<Report> {
    let roots = disks()?;
    let mut report = Report::default();
    let remove = |e: &Entry| -> Result<()> {
        if prefs.protected(&e.path) {
            return Err(Error::other("Protegido pela lista de exclusões."));
        }
        check(e)?;
        remove_inventory(validate(&roots, e)?)?;
        if e.path.try_exists()? {
            return Err(Error::other("Pasta recriada ou bloqueada"));
        }
        Ok(())
    };
    // Reuse a bounded number of workers, balancing large and small folders.
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| -> Result<()> {
        let mut workers = Vec::new();
        for _ in 0..selected.len().min(4) {
            workers.push(scope.spawn(|| {
                let mut results = Vec::new();
                while let Some(e) = selected.get(next.fetch_add(1, Ordering::Relaxed)) {
                    results.push((e, remove(e)));
                }
                results
            }));
        }
        for worker in workers {
            for (e, result) in worker
                .join()
                .map_err(|_| Error::other("Operação interrompida"))?
            {
                match result {
                    Ok(()) => report.items.push(e.clone()),
                    Err(err) => report.errors.push(format!("{} — {err}", e.path.display())),
                }
            }
        }
        Ok(())
    })?;
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drives() {
        assert!(!disks().unwrap().is_empty());
    }
    #[test]
    fn recursive() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let roots = [root.clone()];
        for folder in [
            "User/App/ShaderCACHE/cache",
            "User/App/Code Cache",
            "AndroidStudio2026.2/index",
            "normal/index",
            "Trash/cache",
            ".git/cache",
            "CacheProject/.git",
            "User/__pycache__",
        ] {
            let path = root.join(folder);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("file"), "123").unwrap();
        }
        let report = scan(&roots, &AtomicBool::new(false)).unwrap();
        assert_eq!(report.items.len(), 4, "{:?}", report.items);
        for item in &report.items {
            assert_eq!(item.bytes, 3);
            validate(&roots, item).unwrap();
        }
        let item = &report.items[0];
        fs::write(item.path.join("new"), "data").unwrap();
        assert!(validate(&roots, item).is_err());
        assert!(scan(&roots, &AtomicBool::new(true)).is_err());
    }
    #[test]
    fn processes() {
        assert!(ide::busy(
            Path::new("AndroidStudio2026.1/index"),
            &Processes::from(["studio64".into()])
        ));
    }
    #[test]
    fn permanent_fixture() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("TRTweaks-test-cache");
        fs::create_dir(&folder).unwrap();
        fs::create_dir(folder.join("nested")).unwrap();
        for i in 0..500 {
            fs::write(folder.join("nested").join(i.to_string()), [7; 4096]).unwrap();
        }
        fs::write(tmp.path().join("keep"), "preserve").unwrap();
        let item = inspect(&folder, &AtomicBool::new(false)).unwrap();
        let t = std::time::Instant::now();
        let result = clean(&[item]).unwrap();
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        println!("500 files: {:?}", t.elapsed());
        assert!(tmp.path().join("keep").exists());
        assert!(!folder.exists());
    }
}

#[test]
#[ignore = "Leitura completa dos discos locais"]
fn scan_local_disks() {
    let roots = disks().unwrap();
    let report = scan(&roots, &AtomicBool::new(false)).unwrap();
    for root in &roots {
        for kind in [
            Kind::Recent,
            Kind::Temporary,
            Kind::Diagnostics,
            Kind::Graphics,
            Kind::Shaders,
            Kind::Dev,
            Kind::Web,
            Kind::Windows,
            Kind::Review,
        ] {
            let items = report
                .items
                .iter()
                .filter(|e| e.kind == kind && e.path.starts_with(root));
            println!(
                "{} {:?} {} {}",
                root.display(),
                kind,
                items.clone().count(),
                items.map(|e| e.bytes).sum::<u64>()
            );
        }
    }
    println!(
        "Discos {:?}, itens {}, ignorados {}, Studio {}",
        roots,
        report.items.len(),
        report.skipped,
        report
            .items
            .iter()
            .filter(|e| e.path.to_string_lossy().contains("AndroidStudio"))
            .count()
    );
}

#[test]
fn browser_guard() {
    let base = browser_base().unwrap();
    let brave = base.join(browsers()[2].0).join("Default/Cache");
    assert!(browser_open(
        &brave,
        &base,
        &Processes::from(["brave".into()])
    ));
    assert!(!browser_open(
        &brave,
        &base,
        &Processes::from(["chrome".into()])
    ));
}

pub fn free_space(disk: &Path) -> Option<u64> {
    space(disk).map(|s| s.0)
}
pub fn space(disk: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = disk.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    let mut total = 0;
    // The root is NUL-terminated and the optional outputs are unused.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            &mut total,
            std::ptr::null_mut(),
        )
    };
    (ok != 0 && total > 0).then_some((free, total))
}
fn dev_paths() -> Result<Vec<(PathBuf, &'static [&'static str])>> {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::other("Perfil indisponível"))?;
    let local = browser_base()?;
    Ok(vec![
        (
            home.join(".gradle/caches"),
            &["studio64", "studio", "java", "javaw", "gradle"],
        ),
        (local.join("pnpm-cache"), &["node", "pnpm"]),
        (local.join("npm-cache/_cacache"), &["node", "npm"]),
        (local.join("pip/Cache"), &["pip", "python", "pythonw"]),
        (home.join(".cargo/registry/cache"), &["cargo", "rustc"]),
        (local.join("npm-cache/_npx"), &["node", "npm", "npx"]),
        (
            home.join(".gradle/wrapper/dists"),
            &["studio64", "studio", "java", "javaw", "gradle"],
        ),
    ])
}
pub fn development(stop: &AtomicBool) -> Result<Report> {
    let mut report = Report::default();
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let paths = ide::paths(&browser_base()?, roaming.as_deref());
    for path in dev_paths()?.into_iter().map(|v| v.0).chain(paths) {
        if path.is_dir()
            && path
                .ancestors()
                .all(|p| checked(p).is_ok() && !protected(p))
        {
            match inspect(&path, stop) {
                Ok(e) => report.items.push(e),
                Err(_) if stop.load(Ordering::Relaxed) => return Err(Error::other("Cancelado")),
                Err(_) => report.skipped += 1,
            }
        }
    }
    report.items.sort_by_key(|e| std::cmp::Reverse(e.bytes));
    Ok(report)
}

#[test]
#[ignore = "Consulta os caches locais sem excluir arquivos"]
fn local_report() {
    let stop = AtomicBool::new(false);
    for report in [development(&stop).unwrap()] {
        println!("Skipped {}", report.skipped);
        for item in report.items {
            println!("{} {}", item.path.display(), item.bytes);
        }
    }
    for drive in disks().unwrap() {
        println!("{} {:?}", drive.display(), free_space(&drive));
    }
}

#[test]
fn mixed_caches() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for name in [
        "Local/D3DSCache/data",
        "Steam/steamapps/shadercache/123/data",
        "App/Default/Cache/Cache_Data/index",
        "user/.cache/app/foo.cache",
        "user/user.pyc",
        "user/Package Cache/setup.exe",
        "Code/CacheProject/main.rs",
        "Code/SomeCache/binary",
        "node_modules/.vite/data",
        "AppData/Local/Microsoft/Windows/Explorer/thumbcache_32.db",
        "src/main.rs",
    ] {
        let p = root.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"123").unwrap();
    }
    let report = scan(&[root.to_owned()], &AtomicBool::new(false)).unwrap();
    assert_eq!(report.items.len(), 8, "{:?}", report.items);
    assert_eq!(
        report
            .items
            .iter()
            .filter(|i| i.kind == Kind::Review)
            .count(),
        3
    );
    let selected: Vec<_> = report
        .items
        .into_iter()
        .filter(|i| i.kind != Kind::Review || i.file)
        .collect();
    let steam = selected
        .iter()
        .find(|e| e.path.ends_with("shadercache"))
        .unwrap();
    let active = activity_for(HashSet::from(["steam".to_owned()])).unwrap();
    assert!(active(steam).is_err());
    assert!(steam.path.exists());
    let result = clean_checked(
        &selected,
        &crate::library::Prefs::default(),
        activity_for(HashSet::new()).unwrap(),
    )
    .unwrap();
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.items.len(), 7);
    for p in [
        "Code/CacheProject/main.rs",
        "src/main.rs",
        "user/Package Cache/setup.exe",
    ] {
        assert!(root.join(p).exists())
    }
}

#[test]
fn cleanup_holds_parents_and_closes_sibling_branches() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("Cache");
    for branch in ["a/one", "a/two", "b"] {
        let dir = folder.join(branch);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("file"), b"ok").unwrap();
    }
    let pinned = temporary::open_directory(&folder, &checked(&folder).unwrap()).unwrap();
    assert!(fs::rename(&folder, tmp.path().join("other")).is_err());
    drop(pinned);
    let entry = inspect(&folder, &AtomicBool::new(false)).unwrap();
    let snapshot = validate(&[tmp.path().to_owned()], &entry).unwrap();
    remove_inventory(snapshot).unwrap();
    assert!(!folder.exists());
}

#[test]
fn new_files_are_never_swept_into_a_confirmed_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("Cache");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("old"), b"old").unwrap();
    let selection = inspect(&folder, &AtomicBool::new(false)).unwrap();
    let snapshot = validate(&[tmp.path().to_owned()], &selection).unwrap();
    let new_file = folder.join("keep");
    fs::write(&new_file, b"new").unwrap();
    assert!(remove_inventory(snapshot).is_err());
    assert_eq!(fs::read(new_file).unwrap(), b"new");
}

#[test]
#[ignore = "Consulta o perfil local sem excluir arquivos"]
fn local_temp_report() {
    let report = app_files(&AtomicBool::new(false)).unwrap();
    for kind in [Kind::Temporary, Kind::Diagnostics, Kind::Recent] {
        let found = report.items.iter().filter(|e| e.kind == kind);
        println!(
            "{kind:?} {} itens {} bytes",
            found.clone().count(),
            found.map(|e| e.bytes).sum::<u64>()
        );
    }
    println!("Ignorados por erro {}", report.skipped);
}

#[test]
fn nested_recent_file_prevents_bulk_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("__pycache__");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("pending.tmp"), b"pending").unwrap();
    let e = inspect(&folder, &AtomicBool::new(false)).unwrap();
    assert!(!e.kind.bulk());
    assert!(validate(&[tmp.path().to_owned()], &e).is_ok());
}

#[test]
fn workers_preserve_changed_items_and_finish_other_folders() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..12 {
        let dir = tmp.path().join(format!("cache-{i}"));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("file"), b"one").unwrap();
    }
    let report = scan(&[tmp.path().to_owned()], &AtomicBool::new(false)).unwrap();
    let changed = tmp.path().join("cache-7/file");
    fs::write(&changed, b"modified").unwrap();
    let cleaned = clean(&report.items).unwrap();
    assert_eq!(cleaned.items.len(), 11);
    assert_eq!(cleaned.errors.len(), 1);
    assert_eq!(fs::read(changed).unwrap(), b"modified");
}

#[test]
fn snapshot_includes_current_executable() {
    let path = std::env::current_exe().unwrap();
    let stem = path
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    assert!(processes().unwrap().contains(&stem));
}
#[test]
fn source_modules_named_cache_are_not_cleanup_targets() {
    let tmp = tempfile::tempdir().unwrap();
    let module = tmp.path().join("src/cache");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("ide.rs"), "mod example;").unwrap();
    assert!(
        scan(&[tmp.path().into()], &AtomicBool::new(false))
            .unwrap()
            .items
            .is_empty()
    );
    let review = inspect(&module, &AtomicBool::new(false)).unwrap();
    assert!(validate(&[tmp.path().into()], &review).is_err());
}

#[test]
fn bulk_cannot_remove_protected_descendants_or_project_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("MyCacheProject");
    let folder = project.join("cache");
    fs::create_dir_all(&folder).unwrap();
    fs::write(project.join("Cargo.toml"), "").unwrap();
    assert_eq!(classify(&project, false), None);
    let saved = folder.join("keep");
    fs::write(&saved, "x").unwrap();
    let prefs = crate::library::Prefs {
        folders: vec![saved.clone()],
        ..Default::default()
    };
    let entry = inspect(&folder, &AtomicBool::new(false)).unwrap();
    let report = clean_with(&[entry], &prefs).unwrap();
    assert!(report.items.is_empty() && report.errors.len() == 1 && saved.exists());
}
#[test]
fn file_prefilter_preserves_categories() {
    for name in [
        "a.tmp",
        "b.TEMP",
        "c.dmp",
        "d.mdmp",
        "e.LOG.old",
        "f.log.1",
        "g.log.gz",
    ] {
        assert!(candidate_file(name.as_ref(), true));
        assert!(candidate_file(name.as_ref(), false));
    }
    for name in ["é.pyc", "other.CacHe", "thumbs.db", "iconcache_32.DB"] {
        assert!(candidate_file(name.as_ref(), false));
        assert!(!candidate_file(name.as_ref(), true));
    }
    assert!(!candidate_file("archive.zip".as_ref(), false));
}
#[test]
fn ambiguous_project_names_survive_full_cleanup() {
    let tmp = tempfile::tempdir().unwrap();
    for folder in [
        "CacheProject",
        "CacheVoid",
        "Cache-Documents",
        "CacheBackup2026",
        "SchoolCacheNotes",
    ] {
        let dir = tmp.path().join(folder);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "keep").unwrap();
    }
    let dir = tmp.path().join("App/Cache-3");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("entry"), "test").unwrap();
    let report = scan(&[tmp.path().to_owned()], &AtomicBool::new(false)).unwrap();
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].path, dir);
    assert!(clean(&report.items).unwrap().errors.is_empty());
    assert!(!dir.exists());
    assert!(tmp.path().join("CacheProject/notes.txt").exists());
}
