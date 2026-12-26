//! Only consider old files in application data and temporary locations.
use super::{Kind, checked};
use std::{fs, io::Result, os::windows::fs::OpenOptionsExt, path::Path, time::Duration};

fn old_enough(path: &Path, days: u64) -> bool {
    let Ok(meta) = checked(path) else {
        return false;
    };
    meta.is_file()
        && !meta.permissions().readonly()
        && meta
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age >= Duration::from_secs(days * 86400))
}

pub(super) fn classify(path: &Path, name: &str) -> Option<Kind> {
    let tmp = name.ends_with(".tmp") || name.ends_with(".temp");
    let dump = name.ends_with(".dmp") || name.ends_with(".mdmp");
    let log = name.ends_with(".log.old") || name.ends_with(".log.1") || name.ends_with(".log.gz");
    if !tmp && !dump && !log {
        return None;
    }
    let local = super::browser_base().ok()?;
    let roaming = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
    let in_profile = path.starts_with(&local) || roaming.is_some_and(|r| path.starts_with(r));
    let in_temp = path.starts_with(std::env::temp_dir())
        || path.starts_with(local.join("Temp"))
        || (in_profile
            && path.ancestors().skip(1).any(|p| {
                p.file_name().is_some_and(|n| {
                    ["temp", "tmp", "tempstate"]
                        .iter()
                        .any(|v| n.eq_ignore_ascii_case(v))
                })
            }));
    if tmp && in_temp {
        if old_enough(path, 7) {
            return Some(Kind::Temporary);
        }
        if old_enough(path, 0) {
            return Some(Kind::Recent);
        }
        return None;
    }
    if in_profile && (tmp || log || dump) && old_enough(path, 30) {
        return Some(Kind::Diagnostics);
    }
    None
}

// Keep the same exclusive handle from the final metadata check through deletion.
pub(super) fn remove_file(path: &Path, expected: &fs::Metadata) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_READ_DATA,
    };
    let handle = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES | FILE_READ_DATA)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(0)
        .open(path)?;
    let actual = handle.metadata()?;
    if actual.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || !actual.is_file()
        || actual.len() != expected.len()
        || actual.modified()? != expected.modified()?
        || actual.created()? != expected.created()?
    {
        return Err(std::io::Error::other("O arquivo mudou desde a análise."));
    }
    dispose(handle)
}

// Keep each parent open without delete sharing until its approved children
// have been processed. A directory must still be empty at disposition time.
pub(super) fn open_directory(path: &Path, expected: &fs::Metadata) -> Result<fs::File> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let handle = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let actual = handle.metadata()?;
    if actual.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || !actual.is_dir()
        || actual.created()? != expected.created()?
        || actual.modified()? != expected.modified()?
    {
        return Err(std::io::Error::other("A pasta mudou desde a análise."));
    }
    Ok(handle)
}

pub(super) fn dispose(handle: fs::File) -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
    };
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // Both handle and disposition live until the synchronous system call returns.
    let ok = unsafe {
        SetFileInformationByHandle(
            handle.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&disposition).cast(),
            std::mem::size_of_val(&disposition) as u32,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;
    #[test]
    fn age_and_lock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.tmp");
        let file = fs::File::create(&path).unwrap();
        assert_eq!(classify(&path, "app.tmp"), Some(Kind::Recent));
        assert!(!Kind::Recent.bulk());
        file.set_modified(SystemTime::now() - Duration::from_secs(8 * 86400))
            .unwrap();
        assert!(remove_file(&path, &file.metadata().unwrap()).is_err());
        drop(file);
        assert_eq!(classify(&path, "app.tmp"), Some(Kind::Temporary));
        assert_eq!(classify(&path, "report.docx"), None);
        let e = super::super::inspect(&path, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        let lock = fs::File::open(&path).unwrap();
        let blocked = super::super::clean(std::slice::from_ref(&e)).unwrap();
        assert_eq!(blocked.errors.len(), 1);
        assert!(path.exists());
        drop(lock);
        assert_eq!(super::super::clean(&[e]).unwrap().items.len(), 1);
        assert!(!path.exists());
    }
}
