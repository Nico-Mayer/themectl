use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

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
/// Runs the work once; the caller may show the title while it runs and
/// read it again at any time, as it changes with the work.
pub type Wait<'a> = &'a dyn Fn(&dyn Fn() -> String, &mut (dyn FnMut() + Send));
pub type OnReport<'a> = &'a mut dyn FnMut(&Report);

fn waited<T: Send>(wait: Wait, title: &dyn Fn() -> String, work: impl FnOnce() -> T + Send) -> T {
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

/// Runs `work` for every job, at most `limit` at once; a new job starts as
/// soon as one ends. Results keep the order of `jobs`.
fn in_parallel<T: Sync, R: Send>(
    jobs: &[T],
    limit: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let (work, next) = (&work, &next);
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..limit.min(jobs.len()))
            .map(|_| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(i) else { break out };
                        out.push((i, work(job)));
                    }
                })
            })
            .collect();
        let mut done = Vec::with_capacity(jobs.len());
        for worker in workers {
            match worker.join() {
                Ok(out) => done.extend(out),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_unstable_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

struct Progress<'a> {
    verb: &'a str,
    labels: Vec<&'a str>,
    state: Mutex<(usize, BTreeSet<usize>)>,
}

impl<'a> Progress<'a> {
    fn new(verb: &'a str, labels: Vec<&'a str>) -> Self {
        Self {
            verb,
            labels,
            state: Mutex::new((0, BTreeSet::new())),
        }
    }

    fn state(&self) -> MutexGuard<'_, (usize, BTreeSet<usize>)> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn start(&self, job: usize) {
        self.state().1.insert(job);
    }

    fn finish(&self, job: usize) {
        let mut state = self.state();
        state.0 += 1;
        state.1.remove(&job);
    }

    /// Jobs start in index order, so the lowest running index has run the
    /// longest.
    fn title(&self) -> String {
        let verb = self.verb;
        if let [label] = self.labels[..] {
            return format!("{verb} {label}");
        }
        let state = self.state();
        let counter = format!("{verb} {}/{}", state.0, self.labels.len());
        match state.1.first() {
            Some(&oldest) => format!("{counter}  {}", self.labels[oldest]),
            None => counter,
        }
    }
}

/// One wait around the network work of all `jobs`, each with its label.
fn fetch_all<T: Sync, R: Send>(
    wait: Wait,
    verb: &str,
    jobs: &[(String, T)],
    work: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let progress = Progress::new(verb, jobs.iter().map(|(label, _)| label.as_str()).collect());
    let indexed: Vec<_> = jobs.iter().map(|(_, job)| job).enumerate().collect();
    let (work, progress) = (&work, &progress);
    waited(wait, &|| progress.title(), || {
        in_parallel(&indexed, PARALLEL, |&(i, job)| {
            progress.start(i);
            let out = work(job);
            progress.finish(i);
            out
        })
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
    let commit = waited(wait, &|| title.clone(), || {
        git::fetch_into(&dir, url, "HEAD")
    })?;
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
    let mut entries: Vec<_> = git_entries(lock, only)?
        .into_iter()
        .map(|entry| {
            let dir = lock::clone_dir(dirs, entry.0, &entry.1);
            let done = cloned(&dir).err();
            (entry, dir, done)
        })
        .collect();

    let checks = jobs(&entries);
    let mut checked = fetch_all(wait, "Checking", &checks, |(dir, url)| {
        Ok::<_, anyhow::Error>((git::remote_head(dir, url)?, git::head(dir)?))
    })
    .into_iter();
    for ((.., pinned), _, done) in entries.iter_mut().filter(|e| e.2.is_none()) {
        *done = match checked.next().expect("one result per job") {
            Ok((remote, head)) if remote == *pinned && head == *pinned => Some(Change::UpToDate),
            Ok(_) => None,
            Err(e) => Some(Change::Failed(format!("{e:#}"))),
        };
    }

    for (_, dir, done) in entries.iter_mut().filter(|e| e.2.is_none()) {
        *done = ready(dir, confirm).err();
    }

    let fetches = jobs(&entries);
    let mut fetched = fetch_all(wait, "Updating", &fetches, |(dir, url)| {
        git::fetch(dir, url, "HEAD")
    })
    .into_iter();

    let mut reports = Vec::new();
    for ((kind, name, url, subdir, commit), dir, done) in entries {
        let change =
            match done {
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
                let head = cloned(&dir).ok().and_then(|()| git::head(&dir).ok());
                if head.as_ref() == Some(&entry.4) {
                    Step::Report(Change::UpToDate)
                } else {
                    match ready(&dir, confirm) {
                        Err(change) => Step::Report(change),
                        Ok(()) => fetch(head, false),
                    }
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

/// Checks that `dir` is a git clone; the error is the report to show
/// instead.
fn cloned(dir: &Path) -> Result<(), Change> {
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
    Ok(())
}

/// Checks that `dir` is a clone that may be changed; the error is the
/// report to show instead.
fn ready(dir: &Path, confirm: ConfirmDiscard) -> Result<(), Change> {
    cloned(dir)?;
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

/// An entry, its clone folder, and its report once it needs no more work.
type Pending = (GitEntry, PathBuf, Option<Change>);

/// Network jobs for the entries that still need work.
fn jobs(entries: &[Pending]) -> Vec<(String, (&PathBuf, &String))> {
    entries
        .iter()
        .filter(|(_, _, done)| done.is_none())
        .map(|((kind, name, url, ..), dir, _)| (format!("{kind} {name}"), (dir, url)))
        .collect()
}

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
