use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Context;

/// Writes `bytes` to `path` atomically. A symlink stays a symlink: the file
/// it points to is replaced and keeps its permissions. Returns false when the
/// content was already equal.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<bool> {
    let real = real_path(path)?;
    let old_meta = std::fs::metadata(&real).ok();
    if old_meta.is_some() && std::fs::read(&real).ok().as_deref() == Some(bytes) {
        return Ok(false);
    }
    let parent = real
        .parent()
        .with_context(|| format!("{} has no parent directory", path.display()))?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("cannot create {}", parent.display()))?;

    let tmp = temp_path(&real);
    let result = (|| {
        std::fs::write(&tmp, bytes)?;
        if let Some(meta) = &old_meta {
            std::fs::set_permissions(&tmp, meta.permissions())?;
        }
        std::fs::rename(&tmp, &real)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("cannot write {}", path.display()));
    }
    Ok(true)
}

fn real_path(path: &Path) -> anyhow::Result<PathBuf> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => std::fs::canonicalize(path)
            .with_context(|| format!("{} is a broken symlink", path.display())),
        _ => Ok(path.to_path_buf()),
    }
}

pub fn temp_path(real: &Path) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = real
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    real.with_file_name(format!(".{name}.themectl-{}-{n}.tmp", std::process::id()))
}

/// Remembers each file's content when a hook first touches it, so the
/// files that really changed can be listed when the hook ends.
#[derive(Default)]
pub struct Tracker {
    before: BTreeMap<PathBuf, Option<Vec<u8>>>,
}

impl Tracker {
    pub fn touch(&mut self, path: &Path) {
        self.before
            .entry(path.to_path_buf())
            .or_insert_with(|| std::fs::read(path).ok());
    }

    pub fn finish(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.before)
            .into_iter()
            .filter(|(path, before)| std::fs::read(path).ok() != *before)
            .map(|(path, _)| path)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_parent_and_skips_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/theme.conf");
        assert!(write_atomic(&path, b"x").unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"x");
        assert!(!write_atomic(&path, b"x").unwrap());
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[cfg(unix)]
    #[test]
    fn keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, "a").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        write_atomic(&path, b"b").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    fn symlink(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(target, link).is_ok();
        #[cfg(windows)]
        return std::os::windows::fs::symlink_file(target, link).is_ok();
    }

    #[test]
    fn keeps_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles/config");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "old").unwrap();
        let link = dir.path().join("config");
        if !symlink(&real, &link) {
            eprintln!("skipped: symlinks not allowed here");
            return;
        }
        write_atomic(&link, b"new").unwrap();
        assert!(
            std::fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(std::fs::read(&real).unwrap(), b"new");
    }

    #[test]
    fn tracker_reports_net_changes_only() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, "1").unwrap();

        let mut t = Tracker::default();
        t.touch(&a);
        write_atomic(&a, b"2").unwrap();
        write_atomic(&a, b"1").unwrap();
        t.touch(&b);
        write_atomic(&b, b"new").unwrap();
        assert_eq!(t.finish(), vec![b.clone()]);
        assert!(t.finish().is_empty());
    }
}
