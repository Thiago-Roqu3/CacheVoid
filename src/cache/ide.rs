//! Match known IDE profiles, never entire projects or configuration directories.
use super::*;

const JETBRAINS: &[(&str, &str, &str)] = &[
    ("AndroidStudioPreview", "Android Studio Preview", "studio"),
    ("AndroidStudio", "Android Studio", "studio"),
    ("IntelliJIdea", "IntelliJ IDEA", "idea"),
    ("IdeaIC", "IntelliJ IDEA", "idea"),
    ("PyCharmCE", "PyCharm", "pycharm"),
    ("PyCharm", "PyCharm", "pycharm"),
    ("WebStorm", "WebStorm", "webstorm"),
    ("PhpStorm", "PhpStorm", "phpstorm"),
    ("CLion", "CLion", "clion"),
    ("GoLand", "GoLand", "goland"),
    ("Rider", "Rider", "rider"),
    ("RustRover", "RustRover", "rustrover"),
    ("DataGrip", "DataGrip", "datagrip"),
    ("DataSpell", "DataSpell", "dataspell"),
    ("RubyMine", "RubyMine", "rubymine"),
    ("Aqua", "Aqua", "aqua"),
];
const EDITORS: &[(&str, &str, &str)] = &[
    ("Code", "VS Code", "code"),
    ("Code - Insiders", "VS Code Insiders", "code - insiders"),
    ("VSCodium", "VSCodium", "vscodium"),
    ("Cursor", "Cursor", "cursor"),
    ("Windsurf", "Windsurf", "windsurf"),
    ("Antigravity", "Antigravity", "antigravity"),
    ("Kiro", "Kiro", "kiro"),
    ("Trae", "Trae", "trae"),
];

fn profile(name: &str) -> Option<(&'static str, &'static str)> {
    JETBRAINS.iter().find_map(|&(prefix, label, exe)| {
        let version = name.strip_prefix(prefix)?;
        (version.contains('.')
            && version
                .split('.')
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
        .then_some((label, exe))
    })
}

fn owner(path: &Path) -> Option<(&'static str, &'static str)> {
    for part in path.ancestors() {
        let Some(name) = part.file_name().and_then(|v| v.to_str()) else {
            continue;
        };
        if let Some(info) = profile(name) {
            return Some(info);
        }
        if let Some(parent) = part.parent() {
            if (parent.ends_with("AppData/Roaming") || parent.ends_with("AppData/Local"))
                && let Some(&(_, label, exe)) = EDITORS
                    .iter()
                    .find(|(folder, _, _)| name.eq_ignore_ascii_case(folder))
            {
                return Some((label, exe));
            }
            if parent.ends_with("AppData/Local") && name == "NetBeans" {
                return Some(("NetBeans", "netbeans"));
            }
            if part.ends_with("Microsoft/VisualStudio") {
                return Some(("Visual Studio", "devenv"));
            }
        }
    }
    None
}
pub(crate) fn name(path: &Path) -> Option<&'static str> {
    owner(path).map(|it| it.0)
}
pub(super) fn busy(path: &Path, tasks: &Processes) -> bool {
    owner(path).is_some_and(|(_, exe)| {
        tasks.contains(exe)
            || tasks.contains(&format!("{exe}64"))
            || (exe == "netbeans" && tasks.contains("javaw"))
    })
}
pub(super) fn known(path: &Path, n: &str) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if n == "index"
        && parent
            .parent()
            .is_some_and(|p| p.ends_with("NetBeans/Cache"))
    {
        return true;
    }
    if matches!(n, "caches" | "index") {
        return parent
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(profile)
            .is_some();
    }
    if n == "componentmodelcache" {
        return parent
            .parent()
            .is_some_and(|p| p.ends_with("Microsoft/VisualStudio"));
    }
    matches!(
        n,
        "cache"
            | "cacheddata"
            | "code cache"
            | "gpucache"
            | "dawngraphitecache"
            | "dawnwebgpucache"
    ) && parent
        .parent()
        .is_some_and(|p| p.ends_with("AppData/Roaming"))
        && parent.file_name().is_some_and(|f| {
            EDITORS
                .iter()
                .any(|(dir, _, _)| f.eq_ignore_ascii_case(dir))
        })
}

fn profiles(root: &Path) -> impl Iterator<Item = PathBuf> {
    let safe = root.ancestors().all(|p| checked(p).is_ok());
    safe.then(|| fs::read_dir(root).ok())
        .flatten()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| checked(p).is_ok_and(|m| m.is_dir()))
}
pub(super) fn paths(local: &Path, roaming: Option<&Path>) -> Vec<PathBuf> {
    let mut out = vec![];
    for dir in ["Google", "JetBrains"] {
        for p in profiles(&local.join(dir)) {
            if p.file_name()
                .and_then(|f| f.to_str())
                .and_then(profile)
                .is_some()
            {
                out.extend([p.join("caches"), p.join("index")]);
            }
        }
    }
    for p in profiles(&local.join("Microsoft/VisualStudio")) {
        out.push(p.join("ComponentModelCache"))
    }
    for p in profiles(&local.join("NetBeans/Cache")) {
        out.push(p.join("index"))
    }
    if let Some(base) = roaming {
        for (editor, _, _) in EDITORS {
            for cache in [
                "Cache",
                "CachedData",
                "Code Cache",
                "GPUCache",
                "DawnGraphiteCache",
                "DawnWebGPUCache",
            ] {
                out.push(base.join(editor).join(cache));
            }
        }
    }
    out
}

#[test]
fn ide_profiles_preserve_user_state() {
    let tmp = tempfile::tempdir().unwrap();
    let local = tmp.path().join("AppData/Local");
    let roaming = tmp.path().join("AppData/Roaming");
    let mut valid = vec![];
    for path in [
        local.join("Google/AndroidStudio2026.2/index"),
        local.join("JetBrains/PyCharm2025.1/caches"),
        roaming.join("Code/CachedData"),
        local.join("Microsoft/VisualStudio/17.0_x/ComponentModelCache"),
    ] {
        fs::create_dir_all(&path).unwrap();
        valid.push(path);
    }
    for path in [
        roaming.join("Code/User"),
        local.join("JetBrains/PyCharm2025.1/LocalHistory"),
        local.join("Google/AndroidStudioProjects/index"),
    ] {
        fs::create_dir_all(path).unwrap();
    }
    let found: Vec<_> = paths(&local, Some(&roaming))
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    assert_eq!(found.len(), valid.len());
    for path in valid {
        assert!(found.contains(&path));
        assert_eq!(classify(&path, false), Some(Kind::Dev));
        assert!(busy(
            &path,
            &Processes::from([
                "studio64".into(),
                "pycharm64".into(),
                "code".into(),
                "devenv".into()
            ])
        ));
    }
}

pub(crate) fn custom(root: &Path, stop: &AtomicBool) -> Result<Report> {
    if !root.is_absolute()
        || root.parent().is_none()
        || !disks()?.iter().any(|d| root.starts_with(d))
        || root
            .ancestors()
            .any(|p| protected(p) || checked(p).is_err())
        || !root.is_dir()
    {
        return Err(Error::other("Informe uma pasta local acessível da IDE."));
    }
    // Unfamiliar profiles are for individual review only. Never remove the supplied root.
    let mut report = scan(&[root.to_owned()], stop)?;
    report.items.retain(|e| {
        !e.file
            && e.path.file_name().is_some_and(|name| {
                matches!(
                    name.to_string_lossy().to_ascii_lowercase().as_str(),
                    "cache"
                        | "caches"
                        | "cacheddata"
                        | "code cache"
                        | "gpucache"
                        | "shadercache"
                        | "cache_data"
                        | "componentmodelcache"
                        | "dawnwebgpucache"
                        | "dawngraphitecache"
                ) || e.kind == Kind::Dev
            })
    });
    Ok(report)
}

#[test]
fn custom_ide_does_not_return_root_or_project_files() {
    let tmp = tempfile::tempdir().unwrap();
    for path in [
        "portable/cache/a",
        "project/main.rs",
        "LocalHistory/cache/log",
        "project/backup/cache/a",
    ] {
        let file = tmp.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"example").unwrap();
    }
    let report = custom(tmp.path(), &AtomicBool::new(false)).unwrap();
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].path, tmp.path().join("portable/cache"));
}
