use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

use super::dirs::Dirs;
use super::git;
use super::lock::{self, Entry, Kind, Lock};
use super::store;
use crate::plugin::manifest::{self, Manifest};

/// What the trust prompt shows before a plugin is installed.
pub struct PluginInfo {
    pub source: String,
    pub commit: Option<String>,
    pub manifest: Manifest,
}

pub struct Installed {
    pub kind: Kind,
    pub name: String,
    pub commit: Option<String>,
    /// Theme ids, for the "run `themectl set`" hint.
    pub ids: Vec<String>,
}

pub type Trust<'a> = &'a mut dyn FnMut(&PluginInfo) -> anyhow::Result<bool>;
pub type ConfirmDiscard<'a> = &'a mut dyn FnMut(&Path) -> bool;
/// Runs the work once; the caller may show the title while it runs.
pub type Wait<'a> = &'a dyn Fn(&str, &mut (dyn FnMut() + Send));
pub type OnReport<'a> = &'a mut dyn FnMut(&Report);

fn waited<T: Send>(wait: Wait, title: &str, work: impl FnOnce() -> T + Send) -> T {
    let mut work = Some(work);
    let mut out = None;
    wait(title, &mut || {
        if let Some(work) = work.take() {
            out = Some(work());
        }
    });
    out.expect("wait runs the work")
}

const PARALLEL: usize = 8;

/// Runs `work` for every job, at most `limit` at once; results keep the
/// order of `jobs`.
fn in_parallel<T: Sync, R: Send>(
    jobs: &[T],
    limit: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let work = &work;
    let mut out = Vec::with_capacity(jobs.len());
    for chunk in jobs.chunks(limit) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk.iter().map(|job| s.spawn(move || work(job))).collect();
            for handle in handles {
                match handle.join() {
                    Ok(result) => out.push(result),
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
        });
    }
    out
}

/// One wait around the network work of all `jobs`, each with its label.
fn fetch_all<T: Sync, R: Send>(
    wait: Wait,
    verb: &str,
    jobs: &[(String, T)],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let title = match jobs {
        [] => return Vec::new(),
        [(label, _)] => format!("{verb} {label}"),
        _ => format!("{verb} {} entries", jobs.len()),
    };
    let work = &work;
    waited(wait, &title, || {
        in_parallel(jobs, PARALLEL, |(_, job)| work(job))
    })
}

pub fn short(commit: &str) -> &str {
    &commit[..7.min(commit.len())]
}

/// Removes its folder when dropped, unless it was kept.
struct TempDir(Option<PathBuf>);

impl TempDir {
    fn keep(mut self) -> PathBuf {
        self.0.take().expect("temp dir is set")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn temp_dir(dirs: &Dirs) -> anyhow::Result<TempDir> {
    let base = dirs.data.join(".tmp");
    let _ = std::fs::remove_dir_all(&base);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = base.join(format!("{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&base).with_context(|| format!("cannot create {}", base.display()))?;
    Ok(TempDir(Some(dir)))
}

/// Installs from a git url or a local plugin folder. `None` when the user
/// declined the trust prompt.
pub fn install(
    dirs: &Dirs,
    lock: &mut Lock,
    source: &str,
    subdir: Option<&str>,
    name: Option<&str>,
    trust: Trust,
    wait: Wait,
) -> anyhow::Result<Option<Installed>> {
    if source.starts_with("https://") || source.starts_with("file://") {
        return install_git(dirs, lock, source, subdir, name, trust, wait);
    }
    if source.contains("://") || source.starts_with("git@") {
        bail!("cannot install from \"{source}\"; use an https:// url");
    }
    if subdir.is_some() || name.is_some() {
        bail!("--subdir and --name only work with a url");
    }
    install_local(dirs, lock, Path::new(source), trust)
}

fn install_git(
    dirs: &Dirs,
    lock: &mut Lock,
    url: &str,
    subdir: Option<&str>,
    name: Option<&str>,
    trust: Trust,
    wait: Wait,
) -> anyhow::Result<Option<Installed>> {
    if let Some(s) = subdir {
        lock::check_subdir(s)?;
    }
    let tmp = temp_dir(dirs)?;
    let dir = tmp.0.clone().expect("temp dir is set");
    let title = format!("Downloading {}", name_from_url(url));
    let commit = waited(wait, &title, || git::fetch_into(&dir, url, "HEAD"))?;
    let root = subdir.map_or(dir.clone(), |s| dir.join(s));
    let folder = subdir.unwrap_or("the repository root");
    let (is_theme, is_plugin) = (
        root.join("theme.toml").is_file(),
        root.join("plugin.toml").is_file(),
    );

    let (kind, name, ids) = match (is_theme, is_plugin) {
        (true, true) => bail!("{url} has both theme.toml and plugin.toml in {folder}"),
        (false, false) => bail!("{url} has no theme.toml or plugin.toml in {folder}"),
        (true, false) => {
            if subdir.is_some() {
                bail!("themes must be at the repository root; install without --subdir");
            }
            let name = match name {
                Some(n) => n.to_string(),
                None => name_from_url(url),
            };
            check_new_theme(dirs, lock, &name)?;
            let ids = store::resolvable_ids(&name, &root)?;
            (Kind::Theme, name, ids)
        }
        (false, true) => {
            if name.is_some() {
                bail!("--name only works for themes; a plugin's name comes from its plugin.toml");
            }
            let manifest = manifest::read(&root)?;
            let name = manifest.name.clone();
            check_new_plugin(dirs, lock, &name)?;
            let info = PluginInfo {
                source: url.to_string(),
                commit: Some(commit.clone()),
                manifest,
            };
            if !trust(&info)? {
                return Ok(None);
            }
            (Kind::Plugin, name, Vec::new())
        }
    };

    let target = lock::clone_dir(dirs, kind, &name);
    std::fs::create_dir_all(target.parent().expect("clone dir has a parent"))?;
    let dir = tmp.keep();
    if let Err(e) = std::fs::rename(&dir, &target) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e).with_context(|| format!("cannot move the clone to {}", target.display()));
    }
    lock.map_mut(kind).insert(
        name.clone(),
        Entry::Git {
            url: url.to_string(),
            subdir: subdir.map(str::to_string),
            commit: commit.clone(),
        },
    );
    lock.save(&dirs.lock_file())?;
    Ok(Some(Installed {
        kind,
        name,
        commit: Some(commit),
        ids,
    }))
}

fn install_local(
    dirs: &Dirs,
    lock: &mut Lock,
    dir: &Path,
    trust: Trust,
) -> anyhow::Result<Option<Installed>> {
    if !dir.is_dir() {
        bail!("{} is not a folder or an https:// url", dir.display());
    }
    if dir.join("theme.toml").is_file() {
        bail!(
            "{} is a theme; put your own themes in {}",
            dir.display(),
            dirs.own_themes().display()
        );
    }
    let manifest = manifest::read(dir)?;
    let name = manifest.name.clone();
    if lock.plugins.contains_key(&name) {
        bail!("plugin {name} is already installed; run `themectl uninstall {name}` first");
    }
    let path = lock::portable_path(dir)?;
    let info = PluginInfo {
        source: path.clone(),
        commit: None,
        manifest,
    };
    if !trust(&info)? {
        return Ok(None);
    }
    lock.plugins.insert(name.clone(), Entry::Path { path });
    lock.save(&dirs.lock_file())?;
    Ok(Some(Installed {
        kind: Kind::Plugin,
        name,
        commit: None,
        ids: Vec::new(),
    }))
}

fn name_from_url(url: &str) -> String {
    let last = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    last.trim_end_matches(".git").to_lowercase()
}

fn check_new_theme(dirs: &Dirs, lock: &Lock, name: &str) -> anyhow::Result<()> {
    if !store::valid_name(name) {
        bail!("\"{name}\" is not a valid theme name; choose one with --name");
    }
    if !store::theme_name_allowed(name) {
        bail!("\"{name}\" is not allowed as a theme name; choose another with --name");
    }
    if lock.themes.contains_key(name) {
        bail!("theme {name} is already installed; run `themectl update {name}`");
    }
    if dirs.own_themes().join(name).join("theme.toml").is_file() {
        bail!("you already have a theme named {name}; choose another name with --name");
    }
    check_free(&lock::clone_dir(dirs, Kind::Theme, name))
}

fn check_new_plugin(dirs: &Dirs, lock: &Lock, name: &str) -> anyhow::Result<()> {
    if lock.plugins.contains_key(name) {
        bail!("plugin {name} is already installed; run `themectl update {name}`");
    }
    check_free(&lock::clone_dir(dirs, Kind::Plugin, name))
}

fn check_free(target: &Path) -> anyhow::Result<()> {
    if target.exists() {
        bail!(
            "{} already exists but is not in themectl.lock; remove it and try again",
            target.display()
        );
    }
    Ok(())
}

/// Removes an entry and its clone; a local plugin's folder stays.
pub fn uninstall(
    dirs: &Dirs,
    lock: &mut Lock,
    name: &str,
    kind: Option<Kind>,
    confirm: ConfirmDiscard,
) -> anyhow::Result<(Kind, Entry)> {
    let kinds: Vec<Kind> = [Kind::Theme, Kind::Plugin]
        .into_iter()
        .filter(|k| kind.is_none_or(|want| want == *k) && lock.map(*k).contains_key(name))
        .collect();
    let kind = match kinds[..] {
        [] => bail!(
            "nothing named {name} is installed; run `themectl plugin list` or `themectl list`"
        ),
        [k] => k,
        _ => bail!("a theme and a plugin are both named {name}; add --theme or --plugin"),
    };
    let dir = lock::clone_dir(dirs, kind, name);
    let git_clone = matches!(lock.map(kind)[name], Entry::Git { .. }) && dir.join(".git").exists();
    if git_clone && git::is_dirty(&dir)? && !confirm(&dir) {
        bail!(
            "{} has local changes; rerun with --yes to discard them",
            dir.display()
        );
    }
    let entry = lock.map_mut(kind).remove(name).expect("entry exists");
    if matches!(entry, Entry::Git { .. }) && dir.exists() {
        std::fs::remove_dir_all(&dir)
            .with_context(|| format!("cannot remove {}", dir.display()))?;
    }
    lock.save(&dirs.lock_file())?;
    Ok((kind, entry))
}

#[derive(Debug, PartialEq)]
pub enum Change {
    UpToDate,
    Moved { from: Option<String>, to: String },
    Skipped(String),
    Failed(String),
}

pub struct Report {
    pub kind: Kind,
    pub name: String,
    pub change: Change,
}

/// Moves git entries to the head of their default branch.
pub fn update(
    dirs: &Dirs,
    lock: &mut Lock,
    only: Option<&str>,
    confirm: ConfirmDiscard,
    wait: Wait,
    on_report: OnReport,
) -> anyhow::Result<Vec<Report>> {
    let entries: Vec<_> = git_entries(lock, only)?
        .into_iter()
        .map(|entry| {
            let dir = lock::clone_dir(dirs, entry.0, &entry.1);
            let rejected = ready(&dir, confirm).err();
            (entry, dir, rejected)
        })
        .collect();
    let jobs: Vec<_> = entries
        .iter()
        .filter(|(_, _, rejected)| rejected.is_none())
        .map(|((kind, name, url, ..), dir, _)| (format!("{kind} {name}"), (dir, url)))
        .collect();
    let mut fetched = fetch_all(wait, "Checking", &jobs, |(dir, url)| {
        git::fetch(dir, url, "HEAD")
    })
    .into_iter();

    let mut reports = Vec::new();
    for ((kind, name, url, subdir, commit), dir, rejected) in entries {
        let change =
            match rejected {
                Some(change) => change,
                None => match fetched.next().expect("one result per job").and_then(|new| {
                    move_to(kind, &name, &url, subdir.as_deref(), &commit, &dir, new)
                }) {
                    Ok(Some(new)) => {
                        set_commit(lock, kind, &name, &new);
                        lock.save(&dirs.lock_file())?;
                        Change::Moved {
                            from: Some(commit),
                            to: new,
                        }
                    }
                    Ok(None) => Change::UpToDate,
                    Err(e) => Change::Failed(format!("{e:#}")),
                },
            };
        let report = Report { kind, name, change };
        on_report(&report);
        reports.push(report);
    }
    lock.save(&dirs.lock_file())?;
    Ok(reports)
}

/// Checks out the fetched commit `new`; `None` when the clone is already
/// there.
fn move_to(
    kind: Kind,
    name: &str,
    url: &str,
    subdir: Option<&str>,
    commit: &str,
    dir: &Path,
    new: String,
) -> anyhow::Result<Option<String>> {
    if new == commit && git::head(dir)? == commit {
        return Ok(None);
    }
    if kind == Kind::Plugin {
        let reinstall = format!("run `themectl uninstall {name}` and `themectl install {url}`");
        let path = subdir.map_or("plugin.toml".to_string(), |s| format!("{s}/plugin.toml"));
        let Some(text) = git::show(dir, &new, &path)? else {
            bail!("the new version has no plugin.toml; {reinstall}");
        };
        let next = manifest::parse(&text).map_err(|p| {
            anyhow::anyhow!("the new version is invalid: {}; {reinstall}", p.join("; "))
        })?;
        let Some(old) = git::show(dir, commit, &path)? else {
            bail!("the installed version has no plugin.toml; {reinstall}");
        };
        let old = manifest::parse(&old).map_err(|p| {
            anyhow::anyhow!(
                "the installed version is invalid: {}; {reinstall}",
                p.join("; ")
            )
        })?;
        if next.name != name || next.api != old.api {
            bail!(
                "the new version changes its name to \"{}\" or its api to {}; {reinstall}",
                next.name,
                next.api
            );
        }
    }
    git::checkout(dir, &new)?;
    Ok(Some(new))
}

/// Brings every git entry to its pinned commit.
pub fn sync(
    dirs: &Dirs,
    lock: &Lock,
    confirm: ConfirmDiscard,
    wait: Wait,
    on_report: OnReport,
) -> anyhow::Result<Vec<Report>> {
    enum Step {
        Report(Change),
        Fetch { from: Option<String>, fresh: bool },
    }
    let fetch = |from, fresh| Step::Fetch { from, fresh };

    let entries: Vec<_> = git_entries(lock, None)?
        .into_iter()
        .map(|entry| {
            let dir = lock::clone_dir(dirs, entry.0, &entry.1);
            let step = if !dir.exists() {
                fetch(None, true)
            } else {
                match ready(&dir, confirm) {
                    Err(change) => Step::Report(change),
                    Ok(()) => match git::head(&dir) {
                        Ok(head) if head == entry.4 => Step::Report(Change::UpToDate),
                        head => fetch(head.ok(), false),
                    },
                }
            };
            (entry, dir, step)
        })
        .collect();
    let jobs: Vec<_> = entries
        .iter()
        .filter_map(|((kind, name, url, _, commit), dir, step)| match step {
            Step::Report(_) => None,
            Step::Fetch { fresh, .. } => {
                Some((format!("{kind} {name}"), (dir, url, commit, *fresh)))
            }
        })
        .collect();
    let mut fetched = fetch_all(wait, "Installing", &jobs, |&(dir, url, commit, fresh)| {
        if fresh {
            git::fetch_into(dir, url, commit)
                .map(|_| ())
                .inspect_err(|_| {
                    let _ = std::fs::remove_dir_all(dir);
                })
        } else {
            git::fetch(dir, url, commit).and_then(|_| git::checkout(dir, commit))
        }
    })
    .into_iter();

    let mut reports = Vec::new();
    for ((kind, name, _, _, commit), _, step) in entries {
        let change = match step {
            Step::Report(change) => change,
            Step::Fetch { from, .. } => match fetched.next().expect("one result per job") {
                Ok(()) => Change::Moved { from, to: commit },
                Err(e) => Change::Failed(format!("{e:#}")),
            },
        };
        let report = Report { kind, name, change };
        on_report(&report);
        reports.push(report);
    }
    Ok(reports)
}

/// Checks that `dir` is a clone that may be changed; the error is the
/// report to show instead.
fn ready(dir: &Path, confirm: ConfirmDiscard) -> Result<(), Change> {
    if !dir.exists() {
        return Err(Change::Skipped(
            "not installed on this machine; run `themectl sync`".into(),
        ));
    }
    if !dir.join(".git").exists() {
        return Err(Change::Failed(format!(
            "{} is not a git clone; remove it and run `themectl sync`",
            dir.display()
        )));
    }
    match git::is_dirty(dir) {
        Ok(false) => Ok(()),
        Ok(true) if confirm(dir) => Ok(()),
        Ok(true) => Err(Change::Skipped(format!(
            "{} has local changes; rerun with --yes to discard them",
            dir.display()
        ))),
        Err(e) => Err(Change::Failed(format!("{e:#}"))),
    }
}

pub(crate) type GitEntry = (Kind, String, String, Option<String>, String);

pub(crate) fn git_entries(lock: &Lock, only: Option<&str>) -> anyhow::Result<Vec<GitEntry>> {
    let out: Vec<GitEntry> = lock
        .entries()
        .filter(|(_, n, _)| only.is_none_or(|o| o == n.as_str()))
        .filter_map(|(k, n, e)| match e {
            Entry::Git {
                url,
                subdir,
                commit,
            } => Some((k, n.clone(), url.clone(), subdir.clone(), commit.clone())),
            Entry::Path { .. } => None,
        })
        .collect();
    if let Some(name) = only
        && out.is_empty()
    {
        bail!(
            "nothing named {name} is installed from git; run `themectl plugin list` or `themectl list`"
        );
    }
    Ok(out)
}

fn set_commit(lock: &mut Lock, kind: Kind, name: &str, new: &str) {
    if let Some(Entry::Git { commit, .. }) = lock.map_mut(kind).get_mut(name) {
        *commit = new.to_string();
    }
}

#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
