use super::*;
use crate::core::git::tests::Remote;
use crate::core::store::Store;
use crate::core::store::tests::{catppuccin, everforest, write_theme};

const PLUGIN: &str = "name = \"ghostty\"\napi = 1\ndescription = \"Ghostty\"\n";

fn setup() -> (tempfile::TempDir, Dirs, Lock) {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::under(tmp.path());
    (tmp, dirs, Lock::default())
}

fn yes(_: &PluginInfo) -> anyhow::Result<bool> {
    Ok(true)
}

fn no_wait(_: &dyn Fn() -> String, work: &mut (dyn FnMut() + Send)) {
    work()
}

fn install(
    dirs: &Dirs,
    lock: &mut Lock,
    source: &str,
    subdir: Option<&str>,
    name: Option<&str>,
    trust: Trust,
) -> anyhow::Result<Option<Installed>> {
    super::install(dirs, lock, source, subdir, name, trust, &no_wait)
}

fn update(
    dirs: &Dirs,
    lock: &mut Lock,
    only: Option<&str>,
    confirm: ConfirmDiscard,
) -> anyhow::Result<Vec<Report>> {
    super::update(dirs, lock, only, confirm, &no_wait, &mut |_| {})
}

fn sync(dirs: &Dirs, lock: &Lock, confirm: ConfirmDiscard) -> anyhow::Result<Vec<Report>> {
    super::sync(dirs, lock, confirm, &no_wait, &mut |_| {})
}

fn theme_remote() -> Remote {
    Remote::new(&[("theme.toml", &catppuccin())])
}

fn err(r: anyhow::Result<Option<Installed>>) -> String {
    format!("{:#}", r.err().expect("an error"))
}

#[test]
fn installs_a_theme() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    let url = format!("{}/", remote.url());
    let done = install(&dirs, &mut lock, &url, None, Some("cat"), &mut yes)
        .unwrap()
        .unwrap();
    assert_eq!((done.kind, done.name.as_str()), (Kind::Theme, "cat"));
    assert!(done.ids.contains(&"cat:latte".to_string()));
    assert!(dirs.cloned_themes().join("cat/.git").exists());
    assert_eq!(Lock::load(&dirs.lock_file()).unwrap(), lock);
    assert!(Store::new(&dirs, &lock).resolve("cat:mocha").is_ok());
    assert!(!dirs.data.join(".tmp").read_dir().unwrap().any(|_| true));
}

#[test]
fn installs_a_theme_without_variants() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = Remote::new(&[("theme.toml", &everforest())]);
    let done = install(
        &dirs,
        &mut lock,
        &remote.url(),
        None,
        Some("forest"),
        &mut yes,
    )
    .unwrap()
    .unwrap();
    assert_eq!(done.ids, ["forest"]);
    assert!(Store::new(&dirs, &lock).resolve("forest").is_ok());
}

#[test]
fn refuses_old_format_and_reserved_name() {
    let (_tmp, dirs, mut lock) = setup();
    let old = Remote::new(&[(
        "theme.toml",
        "[defaults]
appearance = \"dark\"
[variants.a]
",
    )]);
    let e = err(install(
        &dirs,
        &mut lock,
        &old.url(),
        None,
        Some("old"),
        &mut yes,
    ));
    assert!(
        e.contains("move the keys of [defaults] to the top level"),
        "{e}"
    );
    let remote = theme_remote();
    let e = err(install(
        &dirs,
        &mut lock,
        &remote.url(),
        None,
        Some("random"),
        &mut yes,
    ));
    assert!(e.contains("not allowed") && e.contains("--name"), "{e}");
    assert!(lock.themes.is_empty());
}

#[test]
fn theme_name_from_url() {
    assert_eq!(
        name_from_url("https://github.com/themectl/Nord.git"),
        "nord"
    );
    assert_eq!(
        name_from_url("https://github.com/a/rose-pine/"),
        "rose-pine"
    );
}

#[test]
fn theme_conflicts() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    let url = remote.url();
    write_theme(&dirs.own_themes(), "mine", &catppuccin());
    assert!(
        err(install(
            &dirs,
            &mut lock,
            &url,
            None,
            Some("mine"),
            &mut yes
        ))
        .contains("--name")
    );

    std::fs::create_dir_all(dirs.cloned_themes().join("old")).unwrap();
    let e = err(install(&dirs, &mut lock, &url, None, Some("old"), &mut yes));
    assert!(e.contains("old") && e.contains("remove it"), "{e}");

    install(&dirs, &mut lock, &url, None, Some("cat"), &mut yes).unwrap();
    assert!(
        err(install(&dirs, &mut lock, &url, None, Some("cat"), &mut yes))
            .contains("themectl update cat")
    );
    assert!(err(install(&dirs, &mut lock, &url, None, Some("Bad"), &mut yes)).contains("valid"));
    assert!(!dirs.data.join(".tmp").read_dir().unwrap().any(|_| true));
}

#[test]
fn rejects_bad_sources() {
    let (_tmp, dirs, mut lock) = setup();
    for url in ["git@github.com:a/b.git", "http://example.com/x"] {
        assert!(err(install(&dirs, &mut lock, url, None, None, &mut yes)).contains("https://"));
    }
    let empty = Remote::new(&[("README.md", "x")]);
    let e = err(install(
        &dirs,
        &mut lock,
        &empty.url(),
        None,
        None,
        &mut yes,
    ));
    assert!(
        e.contains("no theme.toml or plugin.toml") && e.contains(&empty.url()),
        "{e}"
    );
    let broken = Remote::new(&[("theme.toml", "[variants.a]\n")]);
    assert!(
        err(install(
            &dirs,
            &mut lock,
            &broken.url(),
            None,
            Some("b"),
            &mut yes
        ))
        .contains("no theme in b resolves")
    );
    let remote = theme_remote();
    let e = err(install(
        &dirs,
        &mut lock,
        &remote.url(),
        Some("../.."),
        None,
        &mut yes,
    ));
    assert!(e.contains("subdir"), "{e}");
    assert_eq!(lock, Lock::default());
}

#[test]
fn plugin_in_subdir_and_theme_subdir_refused() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = Remote::new(&[
        ("ghostty/plugin.toml", PLUGIN),
        ("ghostty/index.js", ""),
        ("theme/theme.toml", &catppuccin()),
    ]);
    let e = err(install(
        &dirs,
        &mut lock,
        &remote.url(),
        Some("theme"),
        None,
        &mut yes,
    ));
    assert!(e.contains("repository root"), "{e}");
    let done = install(
        &dirs,
        &mut lock,
        &remote.url(),
        Some("ghostty"),
        None,
        &mut yes,
    )
    .unwrap()
    .unwrap();
    assert_eq!((done.kind, done.name.as_str()), (Kind::Plugin, "ghostty"));
    let root = lock::root(&dirs, Kind::Plugin, "ghostty", &lock.plugins["ghostty"]).unwrap();
    assert_eq!(root, dirs.plugins().join("ghostty/ghostty"));
    assert!(
        err(install(
            &dirs,
            &mut lock,
            &remote.url(),
            Some("ghostty"),
            None,
            &mut yes
        ))
        .contains("themectl update ghostty")
    );
}

#[test]
fn declined_plugin_leaves_nothing() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = Remote::new(&[("plugin.toml", PLUGIN), ("index.js", "")]);
    let mut seen = None;
    let mut no = |info: &PluginInfo| {
        seen = Some((info.manifest.name.clone(), info.commit.is_some()));
        Ok(false)
    };
    assert!(
        install(&dirs, &mut lock, &remote.url(), None, None, &mut no)
            .unwrap()
            .is_none()
    );
    assert_eq!(seen, Some(("ghostty".into(), true)));
    assert!(!dirs.plugins().join("ghostty").exists());
    assert!(!dirs.lock_file().exists());
}

#[test]
fn local_plugins() {
    let (tmp, dirs, mut lock) = setup();
    let dir = tmp.path().join("my-plugin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), PLUGIN).unwrap();
    let done = install(
        &dirs,
        &mut lock,
        &dir.display().to_string(),
        None,
        None,
        &mut yes,
    )
    .unwrap()
    .unwrap();
    assert_eq!(done.name, "ghostty");
    assert!(matches!(&lock.plugins["ghostty"], Entry::Path { .. }));
    assert_eq!(
        lock::root(&dirs, Kind::Plugin, "ghostty", &lock.plugins["ghostty"]).unwrap(),
        dir
    );

    let theme = write_theme(tmp.path(), "a-theme", &catppuccin());
    let e = err(install(
        &dirs,
        &mut lock,
        &theme.display().to_string(),
        None,
        None,
        &mut yes,
    ));
    assert!(e.contains("is a theme"), "{e}");
}

#[test]
fn uninstall_rules() {
    let (tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(
        &dirs,
        &mut lock,
        &remote.url(),
        None,
        Some("nord"),
        &mut yes,
    )
    .unwrap();
    let local = tmp.path().join("nord-plugin");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("plugin.toml"), PLUGIN.replace("ghostty", "nord")).unwrap();
    install(
        &dirs,
        &mut lock,
        &local.display().to_string(),
        None,
        None,
        &mut yes,
    )
    .unwrap();

    let e = format!(
        "{:#}",
        uninstall(&dirs, &mut lock, "nord", None, &mut never).unwrap_err()
    );
    assert!(e.contains("--theme or --plugin"), "{e}");
    assert!(
        uninstall(&dirs, &mut lock, "nope", None, &mut never)
            .unwrap_err()
            .to_string()
            .contains("themectl list")
    );

    uninstall(&dirs, &mut lock, "nord", Some(Kind::Plugin), &mut never).unwrap();
    assert!(local.join("plugin.toml").exists());
    uninstall(&dirs, &mut lock, "nord", None, &mut never).unwrap();
    assert!(!dirs.cloned_themes().join("nord").exists());
    assert_eq!(Lock::load(&dirs.lock_file()).unwrap(), Lock::default());
}

fn always(_: &Path) -> bool {
    true
}

fn never(_: &Path) -> bool {
    false
}

#[test]
fn update_moves_to_new_commit() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    assert_eq!(r[0].change, Change::UpToDate);

    let new = remote.commit(&[("README.md", "x")]);
    let r = update(&dirs, &mut lock, Some("cat"), &mut never).unwrap();
    assert!(matches!(&r[0].change, Change::Moved { to, .. } if *to == new));
    assert_eq!(git::head(&dirs.cloned_themes().join("cat")).unwrap(), new);
    assert!(
        matches!(&Lock::load(&dirs.lock_file()).unwrap().themes["cat"], Entry::Git { commit, .. } if *commit == new)
    );
    assert!(update(&dirs, &mut lock, Some("nope"), &mut never).is_err());
}

#[test]
fn update_fetches_nothing_when_nothing_is_new() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    let fetch_head = dirs.cloned_themes().join("cat/.git/FETCH_HEAD");
    std::fs::remove_file(&fetch_head).unwrap();

    let titles = std::cell::RefCell::new(Vec::new());
    let wait = |title: &dyn Fn() -> String, work: &mut (dyn FnMut() + Send)| {
        titles.borrow_mut().push(title());
        work()
    };
    let r = super::update(&dirs, &mut lock, None, &mut never, &wait, &mut |_| {}).unwrap();
    assert_eq!(r[0].change, Change::UpToDate);
    assert_eq!(*titles.borrow(), ["Checking theme cat"]);
    assert!(!fetch_head.exists());
}

#[test]
fn update_moves_a_clone_back_to_the_pinned_commit() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    let clone = dirs.cloned_themes().join("cat");
    let old = git::head(&clone).unwrap();
    let new = remote.commit(&[("README.md", "x")]);
    update(&dirs, &mut lock, None, &mut never).unwrap();
    git::checkout(&clone, &old).unwrap();

    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    assert!(matches!(&r[0].change, Change::Moved { to, .. } if *to == new));
    assert_eq!(git::head(&clone).unwrap(), new);
}

#[test]
fn update_refuses_breaking_plugins() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = Remote::new(&[("plugin.toml", PLUGIN), ("index.js", "")]);
    install(&dirs, &mut lock, &remote.url(), None, None, &mut yes).unwrap();
    let pinned = git::head(&dirs.plugins().join("ghostty")).unwrap();

    remote.commit(&[("plugin.toml", &PLUGIN.replace("api = 1", "api = 2"))]);
    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    assert!(
        matches!(&r[0].change, Change::Failed(m) if m.contains("themectl uninstall ghostty") && m.contains("themectl install")),
        "{:?}",
        r[0].change
    );
    assert_eq!(git::head(&dirs.plugins().join("ghostty")).unwrap(), pinned);

    remote.commit(&[("plugin.toml", "")]);
    std::fs::remove_file(remote.dir.path().join("work/plugin.toml")).unwrap();
    remote.commit(&[]);
    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    assert!(
        matches!(&r[0].change, Change::Failed(m) if m.contains("no plugin.toml")),
        "{:?}",
        r[0].change
    );
}

#[test]
fn update_and_sync_respect_local_changes() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    let notes = dirs.cloned_themes().join("cat/notes.txt");
    std::fs::write(&notes, "mine").unwrap();
    let mut not_asked = |dir: &Path| panic!("asked about {}", dir.display());
    let r = update(&dirs, &mut lock, None, &mut not_asked).unwrap();
    assert_eq!(r[0].change, Change::UpToDate);
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "mine");

    remote.commit(&[("README.md", "x")]);
    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    assert!(
        matches!(&r[0].change, Change::Skipped(m) if m.contains("local changes")),
        "{:?}",
        r[0].change
    );
    let r = update(&dirs, &mut lock, None, &mut always).unwrap();
    assert!(matches!(r[0].change, Change::Moved { .. }));

    let clone = dirs.cloned_themes().join("cat");
    let pinned = git::head(&clone).unwrap();
    std::fs::write(&notes, "mine").unwrap();
    let r = sync(&dirs, &lock, &mut not_asked).unwrap();
    assert_eq!(r[0].change, Change::UpToDate);
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "mine");

    let mut asked = 0;
    let mut count = |_: &Path| {
        asked += 1;
        false
    };
    let other = remote.commit(&[("README.md", "y")]);
    git::fetch(&clone, &remote.url(), "HEAD").unwrap();
    git::checkout(&clone, &other).unwrap();
    let r = sync(&dirs, &lock, &mut count).unwrap();
    assert!(matches!(&r[0].change, Change::Skipped(m) if m.contains("local changes")));
    assert_eq!(asked, 1);
    assert_ne!(git::head(&clone).unwrap(), pinned);
}

#[test]
fn sync_new_machine_and_moved_lock() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    let pinned = git::head(&dirs.cloned_themes().join("cat")).unwrap();
    remote.commit(&[("README.md", "x")]);

    let other = tempfile::tempdir().unwrap();
    let machine = Dirs::under(other.path());
    let r = sync(&machine, &lock, &mut never).unwrap();
    assert!(matches!(&r[0].change, Change::Moved { from: None, to } if *to == pinned));
    assert_eq!(
        git::head(&machine.cloned_themes().join("cat")).unwrap(),
        pinned
    );
    assert_eq!(
        sync(&machine, &lock, &mut never).unwrap()[0].change,
        Change::UpToDate
    );

    update(&dirs, &mut lock, None, &mut never).unwrap();
    let r = sync(&machine, &lock, &mut never).unwrap();
    assert!(matches!(&r[0].change, Change::Moved { from: Some(f), .. } if *f == pinned));
    assert_ne!(
        git::head(&machine.cloned_themes().join("cat")).unwrap(),
        pinned
    );
}

#[test]
fn uninstall_asks_before_discarding_edits() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("cat"), &mut yes).unwrap();
    std::fs::write(dirs.cloned_themes().join("cat/theme.toml"), "edited").unwrap();
    let e = format!(
        "{:#}",
        uninstall(&dirs, &mut lock, "cat", None, &mut never).unwrap_err()
    );
    assert!(e.contains("local changes"), "{e}");
    assert!(lock.themes.contains_key("cat"));
    uninstall(&dirs, &mut lock, "cat", None, &mut always).unwrap();
    assert!(!dirs.cloned_themes().join("cat").exists());
}

#[test]
fn update_and_sync_refuse_folders_without_git() {
    let (tmp, _, _) = setup();
    let status = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(tmp.path())
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::write(tmp.path().join("dotfile"), "mine").unwrap();
    let dirs = Dirs::under(tmp.path());
    let hand_copy = dirs.cloned_themes().join("cat");
    std::fs::create_dir_all(&hand_copy).unwrap();
    std::fs::write(hand_copy.join("theme.toml"), catppuccin()).unwrap();
    let mut lock = crate::core::store::tests::locked(&["cat"]);

    let r = update(&dirs, &mut lock, None, &mut always).unwrap();
    assert!(
        matches!(&r[0].change, Change::Failed(m) if m.contains("not a git clone")),
        "{:?}",
        r[0].change
    );
    let r = sync(&dirs, &lock, &mut always).unwrap();
    assert!(
        matches!(&r[0].change, Change::Failed(m) if m.contains("not a git clone")),
        "{:?}",
        r[0].change
    );
    let head = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(tmp.path())
        .output()
        .unwrap();
    let status = String::from_utf8_lossy(&head.stdout);
    assert!(
        status.contains("dotfile") && !status.contains("HEAD"),
        "{status}"
    );
}

#[test]
fn update_and_sync_report_each_entry_and_wait_only_for_the_network() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    install(&dirs, &mut lock, &remote.url(), None, Some("a"), &mut yes).unwrap();
    install(&dirs, &mut lock, &remote.url(), None, Some("b"), &mut yes).unwrap();
    let new = remote.commit(&[("README.md", "x")]);
    std::fs::write(dirs.cloned_themes().join("b/notes.txt"), "mine").unwrap();

    let titles = std::cell::RefCell::new(Vec::new());
    let wait = |title: &dyn Fn() -> String, work: &mut (dyn FnMut() + Send)| {
        titles.borrow_mut().push(title());
        work()
    };
    let lock_file = dirs.lock_file();
    let mut seen = Vec::new();
    let mut on_report = |r: &Report| {
        let on_disk = Lock::load(&lock_file).unwrap();
        let Entry::Git { commit, .. } = &on_disk.themes[&r.name] else {
            panic!("{} is a git entry", r.name);
        };
        seen.push((r.name.clone(), commit.clone()));
    };
    let reports = super::update(&dirs, &mut lock, None, &mut never, &wait, &mut on_report).unwrap();
    assert_eq!(reports.len(), 2);
    assert_eq!(seen.len(), 2);
    assert_eq!(*titles.borrow(), ["Checking 0/2", "Updating theme a"]);
    assert_eq!(seen[0], ("a".to_string(), new.clone()));
    assert_eq!(seen[1].0, "b");
    assert_ne!(seen[1].1, new);

    titles.borrow_mut().clear();
    let other = tempfile::tempdir().unwrap();
    let machine = Dirs::under(other.path());
    let mut names = Vec::new();
    super::sync(&machine, &lock, &mut never, &wait, &mut |r| {
        names.push(r.name.clone())
    })
    .unwrap();
    assert_eq!(names, ["a", "b"]);
    assert_eq!(*titles.borrow(), ["Installing 0/2"]);
}

#[test]
fn progress_names_the_count_and_the_oldest_running_job() {
    let one = Progress::new("Checking", vec!["theme nord"]);
    assert_eq!(one.title(), "Checking theme nord");
    one.start(0);
    assert_eq!(one.title(), "Checking theme nord");

    let three = Progress::new("Checking", vec!["theme a", "theme b", "plugin c"]);
    assert_eq!(three.title(), "Checking 0/3");
    three.start(0);
    three.start(1);
    assert_eq!(three.title(), "Checking 0/3  theme a");
    three.start(2);
    three.finish(0);
    assert_eq!(three.title(), "Checking 1/3  theme b");
    three.finish(1);
    assert_eq!(three.title(), "Checking 2/3  plugin c");
    three.finish(2);
    assert_eq!(three.title(), "Checking 3/3");
}

#[test]
fn in_parallel_keeps_order_and_passes_a_panic_on() {
    let jobs: Vec<usize> = (0..20).collect();
    let doubled = in_parallel(&jobs, 8, |n| n * 2);
    assert_eq!(doubled, jobs.iter().map(|n| n * 2).collect::<Vec<_>>());

    let caught = std::panic::catch_unwind(|| in_parallel(&[1], 8, |_| panic!("boom")));
    let panic = caught.expect_err("the panic reaches the caller");
    assert_eq!(panic.downcast_ref::<&str>(), Some(&"boom"));
}

#[test]
fn in_parallel_overlaps_jobs_up_to_the_limit() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let arrived = Mutex::new(0);
    let both = Condvar::new();
    let met = in_parallel(&[(), ()], 8, |_| {
        let mut count = arrived.lock().unwrap();
        *count += 1;
        both.notify_all();
        let (count, _) = both
            .wait_timeout_while(count, Duration::from_secs(10), |n| *n < 2)
            .unwrap();
        *count == 2
    });
    assert_eq!(met, [true, true]);

    let (running, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    in_parallel(&[(); 20], 3, |_| {
        most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(5));
        running.fetch_sub(1, Ordering::SeqCst);
    });
    assert!(most.load(Ordering::SeqCst) <= 3);
}

#[test]
fn in_parallel_starts_the_next_job_while_a_slow_one_runs() {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let last_done = Mutex::new(false);
    let signal = Condvar::new();
    let out = in_parallel(&[0, 1, 2], 2, |&n| {
        if n == 0 {
            let done = last_done.lock().unwrap();
            let (done, _) = signal
                .wait_timeout_while(done, Duration::from_secs(10), |done| !*done)
                .unwrap();
            return *done;
        }
        if n == 2 {
            *last_done.lock().unwrap() = true;
            signal.notify_all();
        }
        true
    });
    assert_eq!(out, [true, true, true]);
}

#[test]
fn update_asks_only_for_changed_clones_before_the_fetch() {
    let (_tmp, dirs, mut lock) = setup();
    let remote = theme_remote();
    for name in ["a", "b", "c"] {
        install(&dirs, &mut lock, &remote.url(), None, Some(name), &mut yes).unwrap();
    }
    let quiet = theme_remote();
    install(&dirs, &mut lock, &quiet.url(), None, Some("d"), &mut yes).unwrap();
    remote.commit(&[("README.md", "x")]);
    for name in ["a", "c", "d"] {
        std::fs::write(dirs.cloned_themes().join(name).join("notes.txt"), "mine").unwrap();
    }

    let events = std::cell::RefCell::new(Vec::new());
    let name_of = |dir: &Path| dir.file_name().unwrap().to_string_lossy().into_owned();
    let mut confirm = |dir: &Path| {
        events.borrow_mut().push(format!("ask {}", name_of(dir)));
        name_of(dir) == "c"
    };
    let wait = |title: &dyn Fn() -> String, work: &mut (dyn FnMut() + Send)| {
        events.borrow_mut().push(title());
        work()
    };
    let r = super::update(&dirs, &mut lock, None, &mut confirm, &wait, &mut |_| {}).unwrap();
    assert_eq!(
        *events.borrow(),
        ["Checking 0/4", "ask a", "ask c", "Updating 0/2"]
    );
    assert!(matches!(r[0].change, Change::Skipped(_)));
    assert!(matches!(r[1].change, Change::Moved { .. }));
    assert!(matches!(r[2].change, Change::Moved { .. }));
    assert_eq!(r[3].change, Change::UpToDate);

    events.borrow_mut().clear();
    let r = super::update(&dirs, &mut lock, Some("a"), &mut never, &wait, &mut |_| {}).unwrap();
    assert!(matches!(r[0].change, Change::Skipped(_)));
    assert_eq!(*events.borrow(), ["Checking theme a"]);
}

#[test]
fn one_unreachable_remote_does_not_stop_the_others() {
    let (_tmp, dirs, mut lock) = setup();
    let remotes = [theme_remote(), theme_remote(), theme_remote()];
    for (name, remote) in ["a", "b", "c"].into_iter().zip(&remotes) {
        install(&dirs, &mut lock, &remote.url(), None, Some(name), &mut yes).unwrap();
    }
    let pinned = lock.clone();
    let [first, gone, last] = remotes;
    drop(gone);
    let new = [
        first.commit(&[("README.md", "x")]),
        last.commit(&[("README.md", "y")]),
    ];

    let r = update(&dirs, &mut lock, None, &mut never).unwrap();
    let names: Vec<_> = r.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c"]);
    assert!(matches!(&r[0].change, Change::Moved { to, .. } if *to == new[0]));
    assert!(
        matches!(r[1].change, Change::Failed(_)),
        "{:?}",
        r[1].change
    );
    assert!(matches!(&r[2].change, Change::Moved { to, .. } if *to == new[1]));
    let on_disk = Lock::load(&dirs.lock_file()).unwrap();
    assert_eq!(on_disk, lock);
    assert_eq!(on_disk.themes["b"], pinned.themes["b"]);

    let other = tempfile::tempdir().unwrap();
    let machine = Dirs::under(other.path());
    let r = sync(&machine, &lock, &mut never).unwrap();
    assert!(matches!(r[0].change, Change::Moved { from: None, .. }));
    assert!(
        matches!(r[1].change, Change::Failed(_)),
        "{:?}",
        r[1].change
    );
    assert!(matches!(r[2].change, Change::Moved { from: None, .. }));
    assert!(machine.cloned_themes().join("a/.git").exists());
    assert!(!machine.cloned_themes().join("b").exists());
}
