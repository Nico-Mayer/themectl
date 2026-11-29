use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, bail};

use super::dirs::Dirs;
use super::store;
use crate::plugin::api::fs::write_atomic;
use crate::plugin::api::paths;
use crate::plugin::manifest;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Theme,
    Plugin,
}

impl Kind {
    fn table(self) -> &'static str {
        match self {
            Kind::Theme => "themes",
            Kind::Plugin => "plugins",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Theme => "theme",
            Kind::Plugin => "plugin",
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Git {
        url: String,
        subdir: Option<String>,
        commit: String,
    },
    /// A local plugin folder; `~` stands for the home folder.
    Path { path: String },
}

/// `themectl.lock`: what is installed, shared through dotfiles.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Lock {
    pub themes: BTreeMap<String, Entry>,
    pub plugins: BTreeMap<String, Entry>,
}

impl Lock {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).with_context(|| format!("invalid {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut table: toml::Table = text.parse()?;
        let mut lock = Self::default();
        for kind in [Kind::Theme, Kind::Plugin] {
            let Some(value) = table.remove(kind.table()) else {
                continue;
            };
            let toml::Value::Table(entries) = value else {
                bail!("[{}] must be a table", kind.table());
            };
            for (name, value) in entries {
                let at = format!("[{}.{name}]", kind.table());
                let valid = match kind {
                    Kind::Theme => store::valid_name(&name),
                    Kind::Plugin => manifest::valid_name(&name),
                };
                if !valid {
                    bail!("{at}: \"{name}\" is not a valid {kind} name");
                }
                let toml::Value::Table(fields) = value else {
                    bail!("{at} must be a table");
                };
                let entry = parse_entry(kind, fields).with_context(|| at.clone())?;
                lock.map_mut(kind).insert(name, entry);
            }
        }
        if let Some(key) = table.keys().next() {
            bail!("unknown key \"{key}\"; only [themes] and [plugins] are allowed");
        }
        Ok(lock)
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        write_atomic(path, self.to_text().as_bytes())?;
        Ok(())
    }

    fn to_text(&self) -> String {
        let mut root = toml::Table::new();
        for kind in [Kind::Theme, Kind::Plugin] {
            let mut entries = toml::Table::new();
            for (name, entry) in self.map(kind) {
                let mut t = toml::Table::new();
                match entry {
                    Entry::Git {
                        url,
                        subdir,
                        commit,
                    } => {
                        t.insert("url".into(), url.clone().into());
                        if let Some(s) = subdir {
                            t.insert("subdir".into(), s.clone().into());
                        }
                        t.insert("commit".into(), commit.clone().into());
                    }
                    Entry::Path { path } => {
                        t.insert("path".into(), path.clone().into());
                    }
                }
                entries.insert(name.clone(), t.into());
            }
            if !entries.is_empty() {
                root.insert(kind.table().into(), entries.into());
            }
        }
        toml::to_string(&root).expect("lock tables serialize")
    }

    pub fn map(&self, kind: Kind) -> &BTreeMap<String, Entry> {
        match kind {
            Kind::Theme => &self.themes,
            Kind::Plugin => &self.plugins,
        }
    }

    pub fn map_mut(&mut self, kind: Kind) -> &mut BTreeMap<String, Entry> {
        match kind {
            Kind::Theme => &mut self.themes,
            Kind::Plugin => &mut self.plugins,
        }
    }

    /// Every entry with its kind, themes first.
    pub fn entries(&self) -> impl Iterator<Item = (Kind, &String, &Entry)> {
        [Kind::Theme, Kind::Plugin]
            .into_iter()
            .flat_map(move |k| self.map(k).iter().map(move |(n, e)| (k, n, e)))
    }
}

fn parse_entry(kind: Kind, mut f: toml::Table) -> anyhow::Result<Entry> {
    let mut take = |key: &str| -> anyhow::Result<Option<String>> {
        match f.remove(key) {
            None => Ok(None),
            Some(toml::Value::String(s)) => Ok(Some(s)),
            Some(_) => bail!("{key} must be a string"),
        }
    };
    let (url, path, subdir, commit) = (
        take("url")?,
        take("path")?,
        take("subdir")?,
        take("commit")?,
    );
    if let Some(key) = f.keys().next() {
        bail!("unknown key \"{key}\"");
    }
    match (url, path) {
        (Some(url), None) => {
            check_url(&url)?;
            let Some(commit) = commit else {
                bail!("commit is missing");
            };
            let hex = commit
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
            if !matches!(commit.len(), 40 | 64) || !hex {
                bail!("commit \"{commit}\" is not a full commit hash");
            }
            if let Some(s) = &subdir {
                if kind == Kind::Theme {
                    bail!("themes cannot have a subdir");
                }
                check_subdir(s)?;
            }
            Ok(Entry::Git {
                url,
                subdir,
                commit,
            })
        }
        (None, Some(path)) if kind == Kind::Plugin && subdir.is_none() && commit.is_none() => {
            Ok(Entry::Path { path })
        }
        (None, Some(_)) if kind == Kind::Theme => bail!("themes cannot have a path"),
        (None, Some(_)) => bail!("a path entry cannot have subdir or commit"),
        (Some(_), Some(_)) => bail!("has both url and path"),
        (None, None) => bail!("needs url or path"),
    }
}

pub fn check_url(url: &str) -> anyhow::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("file://")) {
        bail!("url \"{url}\" must start with https://");
    }
    Ok(())
}

/// A subdir must stay inside its clone: plain folder names only.
pub fn check_subdir(subdir: &str) -> anyhow::Result<()> {
    let parts: Vec<_> = Path::new(subdir).components().collect();
    if parts.is_empty() || !parts.iter().all(|c| matches!(c, Component::Normal(_))) {
        bail!("subdir \"{subdir}\" must be a folder inside the repository");
    }
    Ok(())
}

/// Blocks until no other themectl changes `themectl.lock` or the clones;
/// the returned file holds that lock until it is dropped.
pub fn hold(dirs: &Dirs) -> anyhow::Result<std::fs::File> {
    std::fs::create_dir_all(&dirs.data)
        .with_context(|| format!("cannot create {}", dirs.data.display()))?;
    let path = dirs.data.join("install.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            eprintln!("Waiting for another themectl install, uninstall, update or sync to finish.");
            file.lock()
                .with_context(|| format!("cannot lock {}", path.display()))?;
        }
        Err(std::fs::TryLockError::Error(e)) => {
            return Err(e).with_context(|| format!("cannot lock {}", path.display()));
        }
    }
    Ok(file)
}

/// Clone folder of a git entry.
pub fn clone_dir(dirs: &Dirs, kind: Kind, name: &str) -> PathBuf {
    match kind {
        Kind::Theme => dirs.cloned_themes().join(name),
        Kind::Plugin => dirs.plugins().join(name),
    }
}

/// Folder with `plugin.toml` or `theme.toml` for an entry.
pub fn root(dirs: &Dirs, kind: Kind, name: &str, entry: &Entry) -> anyhow::Result<PathBuf> {
    Ok(match entry {
        Entry::Git { subdir, .. } => {
            let dir = clone_dir(dirs, kind, name);
            match subdir {
                Some(s) => dir.join(s),
                None => dir,
            }
        }
        Entry::Path { path } => PathBuf::from(paths::expand(path, &paths::home()?)?),
    })
}

/// What the lockfile and the data folder disagree on.
#[derive(Debug, Default)]
pub struct Status {
    pub missing_git: Vec<(Kind, String)>,
    pub missing_path: Vec<(String, String)>,
    /// Folders in the data folder without a git entry; they are not loaded.
    pub orphans: Vec<PathBuf>,
}

impl Status {
    /// One warning for missing clones, one per missing local plugin.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.missing_git.is_empty() {
            let names: Vec<_> = self
                .missing_git
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect();
            out.push(format!(
                "not installed on this machine: {}; run `themectl sync`",
                names.join(", ")
            ));
        }
        for (name, path) in &self.missing_path {
            out.push(format!(
                "local plugin {name} is missing: {path} does not exist"
            ));
        }
        out
    }
}

pub fn status(dirs: &Dirs, lock: &Lock) -> Status {
    let mut status = Status::default();
    for (kind, name, entry) in lock.entries() {
        let marker = match kind {
            Kind::Theme => "theme.toml",
            Kind::Plugin => "plugin.toml",
        };
        let found = root(dirs, kind, name, entry).is_ok_and(|r| r.join(marker).is_file());
        match entry {
            Entry::Git { .. } if !found => status.missing_git.push((kind, name.clone())),
            Entry::Path { path } if !found => {
                status.missing_path.push((name.clone(), path.clone()))
            }
            _ => {}
        }
    }
    for kind in [Kind::Theme, Kind::Plugin] {
        let folder = match kind {
            Kind::Theme => dirs.cloned_themes(),
            Kind::Plugin => dirs.plugins(),
        };
        let Ok(items) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut orphans: Vec<PathBuf> = items
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !matches!(lock.map(kind).get(&name), Some(Entry::Git { .. }))
            })
            .map(|e| e.path())
            .collect();
        orphans.sort();
        status.orphans.extend(orphans);
    }
    status
}

/// `path` written for the lockfile: absolute, `~` for home, `/` separators.
pub fn portable_path(path: &Path) -> anyhow::Result<String> {
    let abs = std::path::absolute(path)?;
    let home = paths::home()?;
    let shown = match abs.strip_prefix(&home) {
        Ok(rest) => Path::new("~").join(rest),
        Err(_) => abs,
    };
    Ok(shown.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "3f2a9c1b3f2a9c1b3f2a9c1b3f2a9c1b3f2a9c1b";

    fn sample() -> Lock {
        let mut lock = Lock::default();
        lock.themes.insert(
            "nord".into(),
            Entry::Git {
                url: "https://github.com/themectl/nord".into(),
                subdir: None,
                commit: SHA.into(),
            },
        );
        lock.plugins.insert(
            "ghostty".into(),
            Entry::Git {
                url: "https://github.com/x/plugins".into(),
                subdir: Some("ghostty".into()),
                commit: SHA.into(),
            },
        );
        lock.plugins.insert(
            "mine".into(),
            Entry::Path {
                path: "~/code/mine".into(),
            },
        );
        lock
    }

    #[test]
    fn round_trip_and_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themectl.lock");
        sample().save(&path).unwrap();
        assert_eq!(Lock::load(&path).unwrap(), sample());
        insta::assert_snapshot!(std::fs::read_to_string(&path).unwrap());
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Lock::load(&dir.path().join("x.lock")).unwrap(),
            Lock::default()
        );
    }

    fn err(text: &str) -> String {
        format!("{:#}", Lock::parse(text).unwrap_err())
    }

    #[test]
    fn merge_conflict_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themectl.lock");
        std::fs::write(&path, "<<<<<<< HEAD\n[themes.a]\n=======\n").unwrap();
        let msg = format!("{:#}", Lock::load(&path).unwrap_err());
        assert!(msg.contains("themectl.lock"), "{msg}");
    }

    #[test]
    fn entries_cannot_escape() {
        let url = "url = \"https://x/y\"\ncommit = \"0123456789abcdef0123456789abcdef01234567\"";
        assert!(err(&format!("[plugins.\"../x\"]\n{url}\n")).contains("../x"));
        let e = err(&format!("[plugins.a]\n{url}\nsubdir = \"../..\"\n"));
        assert!(e.contains("[plugins.a]") && e.contains("../.."), "{e}");
        assert!(err(&format!("[plugins.a]\n{url}\nsubdir = \"/etc\"\n")).contains("subdir"));
        assert!(err(&format!("[themes.\"Bad\"]\n{url}\n")).contains("Bad"));
    }

    #[test]
    fn commits_must_be_full_lowercase_hashes() {
        let entry = |c: &str| format!("[themes.a]\nurl = \"https://x\"\ncommit = \"{c}\"\n");
        assert!(err(&entry("abcdef1")).contains("full commit hash"));
        assert!(err(&entry(&SHA.to_uppercase())).contains("full commit hash"));
        assert!(Lock::parse(&entry(SHA)).is_ok());
    }

    #[test]
    fn entry_shapes() {
        assert!(err("[plugins.a]\nurl = \"https://x\"\npath = \"~/a\"\n").contains("both"));
        assert!(err("[plugins.a]\n").contains("url or path"));
        assert!(err("[plugins.a]\nurl = \"git@x:y\"\ncommit = \"0123456789abcdef0123456789abcdef01234567\"\n").contains("https://"));
        assert!(err("[plugins.a]\nurl = \"https://x\"\n").contains("commit"));
        assert!(err("[themes.a]\npath = \"~/a\"\n").contains("path"));
        assert!(err("[plugins.a]\npath = \"~/a\"\nextra = \"1\"\n").contains("extra"));
        assert!(err("[other]\n").contains("other"));
    }

    #[test]
    fn status_reports_missing_and_orphans() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        std::fs::create_dir_all(dirs.cloned_themes().join("old")).unwrap();
        let theme = dirs.cloned_themes().join("nord");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(theme.join("theme.toml"), "").unwrap();
        let mut lock = sample();
        lock.plugins.insert(
            "gone".into(),
            Entry::Path {
                path: tmp.path().join("nope").display().to_string(),
            },
        );
        let s = status(&dirs, &lock);
        assert_eq!(s.missing_git, [(Kind::Plugin, "ghostty".to_string())]);
        assert_eq!(s.missing_path.len(), 2);
        assert_eq!(s.orphans, [dirs.cloned_themes().join("old")]);
        let w = s.warnings();
        assert!(w[0].contains("plugin ghostty") && w[0].contains("themectl sync"));
        assert!(!w[1].contains("sync"));
    }

    #[test]
    fn hold_excludes_a_second_run() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let held = hold(&dirs).unwrap();
        let other = std::fs::File::open(dirs.data.join("install.lock")).unwrap();
        assert!(matches!(
            other.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(held);
        other.try_lock().unwrap();
    }

    #[test]
    fn portable_paths_use_home_and_slashes() {
        let home = paths::home().unwrap();
        let p = portable_path(&home.join("code").join("mine")).unwrap();
        assert_eq!(p, "~/code/mine");
    }
}
