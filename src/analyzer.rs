//! Read-only inventory. A finding is never a deletion authorization.
use crate::{cache, overview};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Default)]
pub enum View {
    #[default]
    Map,
    Large,
    Old,
    Empty,
    Duplicates,
    Growth,
    Projects,
    Builds,
    Python,
    Android,
    Dependencies,
    Games,
    Recordings,
    Remnants,
}
impl View {
    pub fn label(self) -> &'static str {
        match self {
            Self::Map => crate::l10n::t("Mapa"),
            Self::Large => crate::l10n::t("Arquivos grandes"),
            Self::Old => crate::l10n::t("Antigos"),
            Self::Empty => crate::l10n::t("Pastas vazias"),
            Self::Duplicates => crate::l10n::t("Duplicados"),
            Self::Growth => crate::l10n::t("Crescimento"),
            Self::Projects => crate::l10n::t("Projetos"),
            Self::Builds => crate::l10n::t("Compilações"),
            Self::Python => crate::l10n::t("Ambientes Python"),
            Self::Android => crate::l10n::t("SDKs e emuladores"),
            Self::Dependencies => crate::l10n::t("Dependências repetidas"),
            Self::Games => crate::l10n::t("Jogos"),
            Self::Recordings => crate::l10n::t("Capturas"),
            Self::Remnants => crate::l10n::t("Possíveis resíduos"),
        }
    }
}
#[derive(Default)]
pub struct Scan {
    pub hits: Vec<Hit>,
    pub skipped: usize,
    pub folders: BTreeMap<PathBuf, u64>,
    pub date: String,
    growth: Vec<Hit>,
}
pub struct Hit {
    pub view: View,
    pub path: PathBuf,
    pub bytes: u64,
    pub note: String,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub date: String,
    pub folders: BTreeMap<PathBuf, u64>,
}
impl Scan {
    fn add(&mut self, view: View, path: &Path, bytes: u64, note: &str) {
        self.hits.push(Hit {
            view,
            path: path.into(),
            bytes,
            note: note.into(),
        })
    }
    pub fn for_view(&self, view: View) -> &[Hit] {
        if view == View::Growth {
            return &self.growth;
        }
        let start = self.hits.partition_point(|h| h.view < view);
        let rest = &self.hits[start..];
        &rest[..rest.partition_point(|h| h.view == view)]
    }
    pub fn snapshot(&mut self) -> Snapshot {
        Snapshot {
            date: self.date.clone(),
            folders: std::mem::take(&mut self.folders),
        }
    }
    pub fn compare(&mut self, current: &Snapshot, old: &Snapshot) {
        self.growth.clear();
        for (folder, bytes) in &current.folders {
            if let Some(prev) = old.folders.get(folder)
                && bytes > prev
            {
                self.growth.push(Hit {
                    view: View::Growth,
                    path: folder.clone(),
                    bytes: bytes - prev,
                    note: format!("{} → {}", crate::amount(*prev), crate::amount(*bytes)),
                });
            }
        }
        self.growth
            .sort_unstable_by_key(|e| std::cmp::Reverse(e.bytes));
    }
}
fn fingerprint(p: &Path, stop: &AtomicBool, buf: &mut [u8]) -> io::Result<[u8; 32]> {
    let mut file = fs::File::open(p)?;
    let mut hasher = Sha256::new();

    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("Cancelado"));
        }
        let n = file.read(buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}
fn age(m: &fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(0, |d| d.as_secs() / 86400)
}
fn is_project(n: &str) -> bool {
    matches!(
        n,
        "cargo.toml"
            | "package.json"
            | "pyproject.toml"
            | "pom.xml"
            | "settings.gradle"
            | "settings.gradle.kts"
            | "go.mod"
            | "pubspec.yaml"
            | "cmakelists.txt"
            | "requirements.txt"
    ) || n.ends_with(".sln")
        || n.ends_with(".csproj")
}
pub fn build_folder(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    match path.file_name().and_then(|s| s.to_str()).unwrap_or("") {
        "node_modules" | "dist" | ".next" => parent.join("package.json").is_file(),
        "target" => parent.join("Cargo.toml").is_file() || parent.join("pom.xml").is_file(),
        "build" | ".gradle" => [
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
            "pubspec.yaml",
            "CMakeLists.txt",
        ]
        .iter()
        .any(|n| parent.join(n).is_file()),
        _ => false,
    }
}
fn component(p: &Path, n: &str) -> bool {
    p.components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case(n))
}
pub fn gamer(path: &Path) -> bool {
    let s = path.to_string_lossy().to_lowercase();
    [
        "steam",
        "epic games",
        "epicgames",
        "fortnite",
        "riot games",
        "battle.net",
        "blizzard",
        "ea desktop",
        "electronic arts",
        "ubisoft",
        "gog galaxy",
        "rockstar games",
        "xboxgames",
        "shadercache",
        "d3dscache",
        "nvidia",
        "dxcache",
        "glcache",
    ]
    .iter()
    .any(|n| s.contains(n))
}
// A frame owns only the current directory and its unvisited children.
// Completed subtrees contribute their totals once and can be dropped.
struct Folder {
    dir: PathBuf,
    children: Vec<PathBuf>,
    bytes: u64,
    newest: u64,
    project: bool,
    venv: bool,
    package: Option<String>,
}
pub fn run(
    roots: &[PathBuf],
    minimum: u64,
    days: u64,
    duplicates: bool,
    stop: &AtomicBool,
) -> io::Result<Scan> {
    let mut scan = Scan {
        date: overview::now(),
        ..Default::default()
    };
    let mut sizes: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut packages: HashMap<String, Vec<(PathBuf, u64)>> = HashMap::new();
    let mut game_dirs: HashMap<String, Vec<(PathBuf, u64)>> = HashMap::new();
    for root in roots {
        if !root.is_absolute()
            || !root.is_dir()
            || root
                .ancestors()
                .any(|p| cache::protected(p) || cache::checked(p).is_err())
        {
            return Err(io::Error::other("Pasta inacessível ou protegida"));
        }
        let mut branch: Vec<Folder> = Vec::new();
        let mut next = Some(root.clone());
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(io::Error::other("Cancelado"));
            }
            if let Some(dir) = next.take().or_else(|| branch.last_mut()?.children.pop()) {
                let Ok(entries) = fs::read_dir(&dir) else {
                    scan.skipped += 1;
                    continue;
                };
                let mut children = Vec::new();
                let mut package = None;
                let mut empty = true;
                let mut project = false;
                let mut venv = false;
                let mut newest = u64::MAX;
                let mut sum = 0u64;
                for item in entries {
                    if stop.load(Ordering::Relaxed) {
                        return Err(io::Error::other("Cancelado"));
                    }
                    empty = false;
                    let Ok(item) = item else {
                        scan.skipped += 1;
                        continue;
                    };
                    let Ok(meta) = item.metadata() else {
                        scan.skipped += 1;
                        continue;
                    };
                    use std::os::windows::fs::MetadataExt;
                    if meta.file_attributes() & 0x1400 != 0 {
                        continue;
                    }
                    let path = item.path();
                    if meta.is_dir() {
                        if !cache::protected(&path)
                            || item.file_name().eq_ignore_ascii_case("screenshots")
                        {
                            children.push(path)
                        }
                        continue;
                    }
                    if !meta.is_file() {
                        continue;
                    }
                    let n = item.file_name().to_string_lossy().to_ascii_lowercase();
                    let bytes = meta.len();
                    sum += bytes;
                    let elapsed = age(&meta);
                    newest = newest.min(elapsed);
                    project |= is_project(&n);
                    venv |= n == "pyvenv.cfg";
                    if n == "package.json"
                        && component(&dir, "node_modules")
                        && bytes < 512 * 1024
                        && let Ok(b) = fs::read(&path)
                        && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&b)
                        && let (Some(name), Some(version)) =
                            (json["name"].as_str(), json["version"].as_str())
                    {
                        package = Some(format!("{name}@{version}"));
                    }
                    if bytes >= minimum {
                        let index = scan.hits.len();
                        scan.add(View::Large, &path, bytes, "");
                        if elapsed >= days {
                            scan.add(View::Old, &path, bytes, &format!("{elapsed} d"))
                        }
                        if duplicates && bytes > 0 {
                            sizes.entry(bytes).or_default().push(index)
                        }
                    }
                    if elapsed >= days
                        && (component(&dir, "Captures")
                            || component(&dir, "Screenshots")
                            || component(&dir, "Recordings")
                            || component(&dir, "Videos"))
                        && matches!(
                            n.rsplit('.').next(),
                            Some("mp4" | "mov" | "webm" | "mkv" | "avi" | "png" | "jpg")
                        )
                    {
                        scan.add(View::Recordings, &path, bytes, &format!("{elapsed} d"))
                    }
                }
                if empty && dir != *root {
                    scan.add(View::Empty, &dir, 0, "")
                }
                branch.push(Folder {
                    dir,
                    children,
                    bytes: sum,
                    newest,
                    project,
                    venv,
                    package,
                });
                continue;
            }
            let Some(Folder {
                dir,
                bytes,
                newest,
                project,
                venv,
                package,
                ..
            }) = branch.pop()
            else {
                break;
            };
            if let Some(pkg) = package {
                packages.entry(pkg).or_default().push((dir.clone(), bytes));
            }
            let Some(ancestor) = branch.last_mut() else {
                break;
            };
            ancestor.bytes += bytes;
            ancestor.newest = ancestor.newest.min(newest);
            let parent = ancestor.dir.as_path();
            let n = dir.file_name().unwrap_or_default().to_string_lossy();
            let in_deps = component(&dir, "node_modules")
                || component(&dir, "site-packages")
                || component(&dir, "registry")
                || component(&dir, ".gradle");
            if parent == root {
                scan.add(View::Map, &dir, bytes, "")
            }
            if bytes >= 1024 * 1024 || parent == root {
                scan.folders.insert(dir.clone(), bytes);
            }
            if project && !in_deps {
                scan.add(
                    View::Projects,
                    &dir,
                    bytes,
                    if newest >= days && newest != u64::MAX {
                        crate::l10n::t("Possível projeto inativo")
                    } else {
                        ""
                    },
                )
            }
            if build_folder(&dir) && !component(parent, "node_modules") {
                scan.add(View::Builds, &dir, bytes, "")
            }
            if venv {
                scan.add(
                    View::Python,
                    &dir,
                    bytes,
                    if newest >= days {
                        crate::l10n::t("Ambiente antigo")
                    } else {
                        ""
                    },
                )
            }
            if n.ends_with(".avd")
                || (component(parent, "Sdk")
                    && parent.file_name().is_some_and(|s| {
                        ["platforms", "build-tools", "ndk", "system-images"]
                            .iter()
                            .any(|k| s.eq_ignore_ascii_case(k))
                    }))
            {
                scan.add(
                    View::Android,
                    &dir,
                    bytes,
                    if newest >= days {
                        crate::l10n::t("Verificar versão")
                    } else {
                        ""
                    },
                )
            }
            if parent.ends_with("steamapps/common")
                || parent.file_name().is_some_and(|s| {
                    [
                        "Games",
                        "Jogos",
                        "Juegos",
                        "Origin Games",
                        "Epic Games",
                        "XboxGames",
                        "EA Games",
                        "GOG Games",
                    ]
                    .iter()
                    .any(|k| s.eq_ignore_ascii_case(k))
                })
            {
                game_dirs
                    .entry(n.to_lowercase())
                    .or_default()
                    .push((dir.clone(), bytes));
            }
            if (parent.ends_with("AppData/Local") || parent.ends_with("AppData/Roaming"))
                && bytes > 0
                && ![
                    "microsoft",
                    "packages",
                    "temp",
                    "programs",
                    "windows",
                    "cachevoid",
                ]
                .contains(&n.to_lowercase().as_str())
                && dir.metadata().is_ok_and(|m| age(&m) >= days)
                && !dir.join(format!("{n}.exe")).is_file()
            {
                scan.add(
                    View::Remnants,
                    &dir,
                    bytes,
                    crate::l10n::t("Dados antigos. Verifique se o app ainda está instalado."),
                );
            }
        }
    }
    for (pkg, paths) in packages {
        if paths.len() > 1 {
            for (path, size) in paths {
                scan.add(View::Dependencies, &path, size, &pkg);
            }
        }
    }
    for group in game_dirs.values() {
        for (path, size) in group {
            scan.add(
                View::Games,
                path,
                *size,
                if group.len() > 1 {
                    crate::l10n::t("Mesmo nome em várias pastas")
                } else {
                    ""
                },
            )
        }
    }
    let mut group_id = 0;
    let mut buffer = Vec::new();
    for (bytes, paths) in sizes.into_iter().filter(|(_, v)| v.len() > 1) {
        let mut matched = HashMap::<[u8; 32], Vec<usize>>::new();
        for p in paths {
            if stop.load(Ordering::Relaxed) {
                return Err(io::Error::other("Cancelado"));
            }
            if buffer.is_empty() {
                buffer.resize(256 * 1024, 0)
            }
            match fingerprint(&scan.hits[p].path, stop, &mut buffer) {
                Ok(hash) => matched.entry(hash).or_default().push(p),
                Err(e) if stop.load(Ordering::Relaxed) => return Err(e),
                Err(_) => scan.skipped += 1,
            }
        }
        for group in matched.values().filter(|v| v.len() > 1) {
            group_id += 1;
            for &i in group {
                scan.hits.push(Hit {
                    view: View::Duplicates,
                    path: scan.hits[i].path.clone(),
                    bytes,
                    note: format!("Grupo {group_id}"),
                });
            }
        }
    }
    if stop.load(Ordering::Relaxed) {
        return Err(io::Error::other("Cancelado"));
    }
    // Keep rows contiguous so displaying a tab never filters the full inventory.
    scan.hits.sort_unstable_by(|a, b| {
        a.view
            .cmp(&b.view)
            .then(b.bytes.cmp(&a.bytes))
            .then_with(|| a.note.cmp(&b.note))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(scan)
}
pub fn docker(prune: bool) -> io::Result<String> {
    use std::os::windows::process::CommandExt;
    let exe = PathBuf::from(
        std::env::var_os("ProgramFiles")
            .ok_or_else(|| io::Error::other("Docker Desktop indisponível"))?,
    )
    .join("Docker/Docker/resources/bin/docker.exe");
    if !exe.is_file() {
        return Err(io::Error::other("Docker Desktop não encontrado"));
    }
    let result = std::process::Command::new(exe)
        .args(["--host", "npipe:////./pipe/docker_engine"])
        .args(if prune {
            &["builder", "prune", "--filter", "until=168h", "--force"][..]
        } else {
            &["system", "df"][..]
        })
        .creation_flags(0x08000000)
        .output()?;
    Ok(String::from_utf8_lossy(if result.status.success() {
        &result.stdout
    } else {
        &result.stderr
    })
    .into_owned())
}
#[test]
fn duplicate_and_project_inventory() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fs::create_dir_all(root.join("app/target")).unwrap();
    fs::write(root.join("app/Cargo.toml"), "test").unwrap();
    fs::write(root.join("a"), "abc").unwrap();
    fs::write(root.join("b"), "abc").unwrap();
    fs::write(root.join("c"), "xyz").unwrap();
    let r = run(&[root.into()], 1, 0, true, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        r.hits.iter().filter(|h| h.view == View::Duplicates).count(),
        2
    );
    for view in [View::Empty, View::Projects, View::Builds, View::Map] {
        assert!(r.hits.iter().any(|h| h.view == view))
    }
}
#[test]
fn across_volumes_and_growth() {
    let tmp = tempfile::tempdir().unwrap();
    let roots = [tmp.path().join("one"), tmp.path().join("two")];
    for root in &roots {
        let module = root.join("node_modules/fixture");
        fs::create_dir_all(&module).unwrap();
        fs::write(
            module.join("package.json"),
            r#"{"name":"fixture","version":"1"}"#,
        )
        .unwrap();
        fs::create_dir_all(root.join("Games/example/Screenshots")).unwrap();
        fs::write(root.join("Games/example/Screenshots/a.png"), b"abc").unwrap();
    }
    let stop = AtomicBool::new(false);
    let mut report = run(&roots, 1, 0, false, &stop).unwrap();
    for view in [View::Dependencies, View::Recordings, View::Games] {
        assert_eq!(report.for_view(view).len(), 2);
    }
    let old = Snapshot {
        date: "yesterday".into(),
        folders: [(roots[0].join("Games"), 1)].into(),
    };
    let current = report.snapshot();
    report.compare(&current, &old);
    assert!(report.for_view(View::Growth).iter().any(|h| h.bytes == 2));
    stop.store(true, Ordering::Relaxed);
    assert!(run(&roots, 1, 0, false, &stop).is_err());
}
#[test]
fn nested_sizes_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    for (p, n) in [
        ("app/Cargo.toml", 2),
        ("app/src/main.rs", 7),
        ("app/tests/other", 11),
        ("other/bin", 19),
    ] {
        let path = dir.path().join(p);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![0; n]).unwrap();
    }
    let scan = run(&[dir.path().into()], 1, 30, false, &AtomicBool::new(false)).unwrap();
    assert_eq!(scan.folders[&dir.path().join("app")], 20);
    assert_eq!(scan.folders[&dir.path().join("other")], 19);
    assert_eq!(
        scan.hits
            .iter()
            .find(|h| h.view == View::Projects)
            .unwrap()
            .bytes,
        20
    );
}
