use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, bail};

fn exe() -> anyhow::Result<PathBuf> {
    which::which("git")
        .context("git is required for install, update and sync; install git and try again")
}

/// Runs git in `dir` only. `.git` must exist there, so git never falls back
/// to a parent repository.
fn run(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    if !dir.join(".git").exists() {
        bail!("{} is not a git clone", dir.display());
    }
    raw(dir, args)
}

/// Variables that would point git at another repository than `dir`.
const REPO_VARS: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

const STALL_SECS: u32 = 120;

fn command(exe: &Path, dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(exe);
    cmd.arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .stdin(Stdio::null());
    for var in REPO_VARS {
        cmd.env_remove(var);
    }
    if let Some(parent) = dir.parent() {
        cmd.env("GIT_CEILING_DIRECTORIES", parent);
    }
    cmd
}

fn raw(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    let out = command(&exe()?, dir, args)
        .output()
        .context("cannot run git")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("git {} failed: {}", subcommand(args), err.trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn subcommand<'a>(args: &[&'a str]) -> &'a str {
    args.chunks(2)
        .find(|pair| pair[0] != "-c")
        .map_or("", |pair| pair[0])
}

/// Creates an empty repository in `dir`.
pub fn init(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    raw(dir, &["init", "--quiet"]).map(|_| ())
}

/// Fetches `rev` (`HEAD` or a commit hash) from `url` and returns its hash.
pub fn fetch(dir: &Path, url: &str, rev: &str) -> anyhow::Result<String> {
    fetch_within(dir, url, rev, STALL_SECS)
}

/// git ends a network call itself when no data arrives for `stall_secs`, so
/// it cleans up its own lock files and helper processes.
fn run_network(dir: &Path, stall_secs: u32, args: &[&str]) -> anyhow::Result<String> {
    let stall = format!("http.lowSpeedTime={stall_secs}");
    let mut all = vec!["-c", "http.lowSpeedLimit=1", "-c", &stall];
    all.extend_from_slice(args);
    run(dir, &all)
}

fn fetch_within(dir: &Path, url: &str, rev: &str, stall_secs: u32) -> anyhow::Result<String> {
    let args = ["fetch", "--quiet", "--depth", "1", url, rev];
    run_network(dir, stall_secs, &args)
        .with_context(|| format!("cannot fetch {rev} from {url}"))?;
    run(dir, &["rev-parse", "FETCH_HEAD"])
}

/// The commit of the default branch of `url`, without fetching it.
pub fn remote_head(dir: &Path, url: &str) -> anyhow::Result<String> {
    remote_head_within(dir, url, STALL_SECS)
}

fn remote_head_within(dir: &Path, url: &str, stall_secs: u32) -> anyhow::Result<String> {
    let out = run_network(dir, stall_secs, &["ls-remote", url, "HEAD"])
        .with_context(|| format!("cannot check {url} for new commits"))?;
    out.lines()
        .find_map(|line| match line.split_once('\t') {
            Some((hash, "HEAD")) => Some(hash.to_string()),
            _ => None,
        })
        .with_context(|| format!("{url} has no default branch"))
}

pub fn checkout(dir: &Path, commit: &str) -> anyhow::Result<()> {
    run(dir, &["checkout", "--quiet", "--detach", "--force", commit]).map(|_| ())
}

pub fn head(dir: &Path) -> anyhow::Result<String> {
    run(dir, &["rev-parse", "HEAD"])
}

pub fn is_dirty(dir: &Path) -> anyhow::Result<bool> {
    Ok(!run(dir, &["status", "--porcelain"])?.is_empty())
}

/// Content of `path` (with `/`) at `commit`, or `None` when it does not exist.
pub fn show(dir: &Path, commit: &str, path: &str) -> anyhow::Result<Option<String>> {
    let spec = format!("{commit}:{path}");
    if run(dir, &["cat-file", "-e", &spec]).is_err() {
        return Ok(None);
    }
    run(dir, &["show", &spec]).map(Some)
}

/// Fetches `rev` from `url` into a new or existing clone at `dir` and checks
/// it out. Returns the commit hash.
pub fn fetch_into(dir: &Path, url: &str, rev: &str) -> anyhow::Result<String> {
    if !dir.exists() {
        init(dir)?;
    }
    let commit = fetch(dir, url, rev)?;
    checkout(dir, &commit)?;
    Ok(commit)
}

/// `file://` url for a local path, with forward slashes on Windows.
#[cfg(test)]
pub fn file_url(path: &Path) -> String {
    let p = path.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A bare repo with one commit; returns its `file://` url.
    pub struct Remote {
        pub dir: tempfile::TempDir,
        work: PathBuf,
    }

    impl Remote {
        pub fn new(files: &[(&str, &str)]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let bare = dir.path().join("remote.git");
            let work = dir.path().join("work");
            std::fs::create_dir_all(&bare).unwrap();
            git(&bare, &["init", "--quiet", "--bare"]);
            git(
                &bare,
                &["config", "uploadpack.allowReachableSHA1InWant", "true"],
            );
            std::fs::create_dir_all(&work).unwrap();
            git(&work, &["init", "--quiet"]);
            let remote = Self { dir, work };
            remote.commit(files);
            remote
        }

        pub fn url(&self) -> String {
            file_url(&self.dir.path().join("remote.git"))
        }

        /// Writes files, commits and pushes; returns the new commit.
        pub fn commit(&self, files: &[(&str, &str)]) -> String {
            for (name, content) in files {
                let path = self.work.join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, content).unwrap();
            }
            git(&self.work, &["add", "-A"]);
            git(
                &self.work,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "-m",
                    "c",
                ],
            );
            let url = self.url();
            git(
                &self.work,
                &["push", "--quiet", "--force", &url, "HEAD:refs/heads/main"],
            );
            git(
                &self.dir.path().join("remote.git"),
                &["symbolic-ref", "HEAD", "refs/heads/main"],
            );
            git(&self.work, &["rev-parse", "HEAD"])
        }
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn fetch_checkout_and_pin() {
        let remote = Remote::new(&[("theme.toml", "a")]);
        let first = git(&remote.work, &["rev-parse", "HEAD"]);
        let dest = tempfile::tempdir().unwrap();
        let clone = dest.path().join("clone");
        assert_eq!(fetch_into(&clone, &remote.url(), "HEAD").unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(clone.join("theme.toml")).unwrap(),
            "a"
        );
        assert_eq!(head(&clone).unwrap(), first);

        let second = remote.commit(&[("theme.toml", "b")]);
        assert_eq!(fetch_into(&clone, &remote.url(), "HEAD").unwrap(), second);
        assert_eq!(fetch_into(&clone, &remote.url(), &first).unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(clone.join("theme.toml")).unwrap(),
            "a"
        );
        assert_eq!(
            show(&clone, &second, "theme.toml").unwrap().as_deref(),
            Some("b")
        );
        assert_eq!(show(&clone, &second, "nope.toml").unwrap(), None);
    }

    #[test]
    fn dirty_detection() {
        let remote = Remote::new(&[("theme.toml", "a")]);
        let dest = tempfile::tempdir().unwrap();
        let clone = dest.path().join("c");
        fetch_into(&clone, &remote.url(), "HEAD").unwrap();
        assert!(!is_dirty(&clone).unwrap());
        std::fs::write(clone.join("theme.toml"), "edited").unwrap();
        assert!(is_dirty(&clone).unwrap());
    }

    #[test]
    fn never_touches_a_parent_repo() {
        let parent = tempfile::tempdir().unwrap();
        git(parent.path(), &["init", "--quiet"]);
        std::fs::write(parent.path().join("dotfile"), "mine").unwrap();
        let inner = parent.path().join("data/themes/nord");
        std::fs::create_dir_all(&inner).unwrap();
        assert!(
            head(&inner)
                .unwrap_err()
                .to_string()
                .contains("not a git clone")
        );
        assert!(checkout(&inner, "HEAD").is_err());
        assert_eq!(
            std::fs::read_to_string(parent.path().join("dotfile")).unwrap(),
            "mine"
        );
        assert_eq!(git(parent.path(), &["status", "--porcelain"]), "?? dotfile");
        let err = fetch_into(&inner, "file:///x", "HEAD").unwrap_err();
        assert!(format!("{err:#}").contains("not a git clone"), "{err:#}");
    }

    #[test]
    fn inherited_repo_variables_and_prompts_are_cleared() {
        let cmd = command(Path::new("git"), Path::new("/x/y"), &["status"]);
        let envs: Vec<_> = cmd.get_envs().collect();
        for var in REPO_VARS {
            assert!(
                envs.contains(&(std::ffi::OsStr::new(var), None)),
                "{var} not cleared"
            );
        }
        assert!(envs.contains(&(
            std::ffi::OsStr::new("GIT_ASKPASS"),
            Some(std::ffi::OsStr::new(""))
        )));
    }

    #[test]
    fn stalled_fetch_stops_and_leaves_a_usable_clone() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/x", silent.local_addr().unwrap().port());
        let dest = tempfile::tempdir().unwrap();
        let clone = dest.path().join("c");
        init(&clone).unwrap();

        let start = std::time::Instant::now();
        let err = fetch_within(&clone, &url, "HEAD", 2).unwrap_err();
        assert!(start.elapsed() < std::time::Duration::from_secs(60));
        let err = format!("{err:#}");
        assert!(
            err.contains(&url) && err.contains("git fetch failed"),
            "{err}"
        );

        let remote = Remote::new(&[("theme.toml", "a")]);
        fetch_into(&clone, &remote.url(), "HEAD").unwrap();
        std::fs::remove_dir_all(&clone).unwrap();
    }

    #[test]
    fn remote_head_reads_the_newest_commit_without_fetching() {
        let remote = Remote::new(&[("theme.toml", "a")]);
        let dest = tempfile::tempdir().unwrap();
        let clone = dest.path().join("c");
        let first = fetch_into(&clone, &remote.url(), "HEAD").unwrap();
        assert_eq!(remote_head(&clone, &remote.url()).unwrap(), first);

        let second = remote.commit(&[("theme.toml", "b")]);
        assert_eq!(remote_head(&clone, &remote.url()).unwrap(), second);
        assert_eq!(head(&clone).unwrap(), first);
        assert!(show(&clone, &second, "theme.toml").unwrap().is_none());

        let err = remote_head(&clone, "file:///nope/missing.git").unwrap_err();
        assert!(format!("{err:#}").contains("file:///nope/missing.git"));
    }

    #[test]
    fn stalled_remote_head_stops() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/x", silent.local_addr().unwrap().port());
        let dest = tempfile::tempdir().unwrap();
        let clone = dest.path().join("c");
        init(&clone).unwrap();

        let start = std::time::Instant::now();
        let err = remote_head_within(&clone, &url, 2).unwrap_err();
        assert!(start.elapsed() < std::time::Duration::from_secs(60));
        assert!(format!("{err:#}").contains(&url), "{err:#}");
    }

    #[test]
    fn bad_url_fails_without_waiting() {
        let dest = tempfile::tempdir().unwrap();
        let err =
            fetch_into(&dest.path().join("c"), "file:///nope/missing.git", "HEAD").unwrap_err();
        assert!(format!("{err:#}").contains("file:///nope/missing.git"));
    }
}
