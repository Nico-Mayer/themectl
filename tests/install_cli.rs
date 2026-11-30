use std::path::{Path, PathBuf};
use std::process::Command as Std;

use assert_cmd::Command;

const PALETTE: &str = "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#cba6f7\"\nblack = \"#45475a\"\nred = \"#f38ba8\"\ngreen = \"#a6e3a1\"\nyellow = \"#f9e2af\"\nblue = \"#89b4fa\"\nmagenta = \"#f5c2e7\"\ncyan = \"#94e2d5\"\nwhite = \"#bac2de\"\nbright_black = \"#585b70\"\nbright_red = \"#f38ba8\"\nbright_green = \"#a6e3a1\"\nbright_yellow = \"#f9e2af\"\nbright_blue = \"#89b4fa\"\nbright_magenta = \"#f5c2e7\"\nbright_cyan = \"#94e2d5\"\nbright_white = \"#a6adc8\"\n";

fn theme_toml() -> String {
    format!(
        "[defaults]\nappearance = \"dark\"\n\n[defaults.palette]\n{PALETTE}\n[variants.night]\n"
    )
}

const PLUGIN: &str = "name = \"writer\"\napi = 1\ndescription = \"Writes the background\"\nversion = \"0.2.0\"\npalette = true\n";

fn index(text: &str) -> String {
    format!(
        "import {{ fs }} from 'themectl';\nexport function apply(ctx) {{ fs.write(ctx.settings.out, '{text} ' + ctx.palette.background); }}\n"
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Std::new("git")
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

/// A bare repo with the given files; returns its `file://` url.
fn remote(root: &Path, name: &str, files: &[(&str, &str)]) -> String {
    let bare = root.join(format!("{name}.git"));
    let work = root.join(format!("{name}-work"));
    std::fs::create_dir_all(&bare).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    git(&bare, &["init", "--quiet", "--bare"]);
    git(
        &bare,
        &["config", "uploadpack.allowReachableSHA1InWant", "true"],
    );
    git(&work, &["init", "--quiet"]);
    for (file, content) in files {
        std::fs::write(work.join(file), content).unwrap();
    }
    git(&work, &["add", "-A"]);
    git(
        &work,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "--quiet",
            "-m",
            "c",
        ],
    );
    let url = format!(
        "file:///{}",
        bare.display()
            .to_string()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    git(&work, &["push", "--quiet", &url, "HEAD:refs/heads/main"]);
    git(&bare, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    url
}

struct Env {
    tmp: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let env = Self {
            tmp: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(env.config()).unwrap();
        let out = env.tmp.path().join("out.txt");
        std::fs::write(
            env.config().join("themectl.toml"),
            format!(
                "plugins = [\"writer\"]\n\n[writer]\nout = {:?}\n",
                out.display().to_string()
            ),
        )
        .unwrap();
        env
    }

    fn config(&self) -> PathBuf {
        self.tmp.path().join("config")
    }

    fn data(&self) -> PathBuf {
        self.tmp.path().join("data")
    }

    fn out(&self) -> String {
        std::fs::read_to_string(self.tmp.path().join("out.txt")).unwrap_or_default()
    }

    fn cmd(&self, args: &[&str]) -> (bool, String, String) {
        let out = Command::cargo_bin("themectl")
            .unwrap()
            .args(args)
            .current_dir(self.tmp.path())
            .env("THEMECTL_CONFIG_DIR", self.config())
            .env("THEMECTL_DATA_DIR", self.data())
            .env("THEMECTL_CACHE_DIR", self.tmp.path().join("cache"))
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn lock(&self) -> String {
        std::fs::read_to_string(self.config().join("themectl.lock")).unwrap_or_default()
    }
}

#[test]
fn theme_and_plugin_from_git() {
    let env = Env::new();
    let theme = remote(env.tmp.path(), "nord", &[("theme.toml", &theme_toml())]);
    let (ok, out, err) = env.cmd(&["install", &theme]);
    assert!(ok, "{out}{err}");
    assert!(
        out.contains("Installed theme nord (") && out.contains("themectl set nord/night"),
        "{out}"
    );

    let plugin = remote(
        env.tmp.path(),
        "writer",
        &[("plugin.toml", PLUGIN), ("index.js", &index("v1"))],
    );
    let (ok, _, err) = env.cmd(&["install", &plugin]);
    assert!(!ok && err.contains("--yes"), "{err}");
    assert!(!env.lock().contains("writer"));

    let (ok, out, err) = env.cmd(&["install", &plugin, "--yes"]);
    assert!(ok, "{out}{err}");
    assert!(
        out.contains("Plugin writer 0.2.0") && out.contains("run code with your user's rights"),
        "{out}"
    );
    assert!(out.contains("Installed plugin writer ("), "{out}");

    let (ok, out, err) = env.cmd(&["set", "nord/night"]);
    assert!(ok, "{out}{err}");
    assert_eq!(env.out(), "v1 #1e1e2e");

    let (ok, json, _) = env.cmd(&["plugin", "list", "--json"]);
    assert!(ok);
    let rows: serde_json::Value = serde_json::from_str(&json).unwrap();
    let writer = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "writer")
        .unwrap();
    assert_eq!(writer["version"], "0.2.0");
    assert_eq!(writer["missing"], false);

    let (ok, out, _) = env.cmd(&["update"]);
    assert!(
        ok && out.contains("theme nord") && out.contains("up to date"),
        "{out}"
    );

    let (ok, out, err) = env.cmd(&["uninstall", "nord"]);
    assert!(ok, "{out}{err}");
    assert!(err.contains("current theme"), "{err}");
    assert!(!env.data().join("themes/nord").exists());

    let (ok, list, _) = env.cmd(&["plugin", "list"]);
    let (_, ls, _) = env.cmd(&["plugin", "ls"]);
    assert!(ok && list.contains("writer"), "{list}");
    assert_eq!(ls, list);

    let (ok, out, err) = env.cmd(&["rm", "writer"]);
    assert!(ok, "{out}{err}");
    assert!(!env.lock().contains("writer"));
}

#[test]
fn new_machine_sync_and_doctor() {
    let env = Env::new();
    let theme = remote(env.tmp.path(), "nord", &[("theme.toml", &theme_toml())]);
    env.cmd(&["install", &theme]);
    let lock = env.lock();
    let pinned = lock
        .lines()
        .find(|l| l.starts_with("commit"))
        .unwrap()
        .to_string();
    let moved = lock.replace(
        &pinned,
        "commit = \"0000000000000000000000000000000000000000\"",
    );
    std::fs::write(env.config().join("themectl.lock"), moved).unwrap();
    let (_, out, _) = env.cmd(&["doctor"]);
    assert!(
        out.contains("not at the commit in themectl.lock: theme nord"),
        "{out}"
    );
    std::fs::write(env.config().join("themectl.lock"), lock).unwrap();

    std::fs::remove_dir_all(env.data()).unwrap();
    std::fs::create_dir_all(env.data().join("plugins/old")).unwrap();

    let (ok, out, _) = env.cmd(&["doctor"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("theme nord") && out.contains("themectl sync"),
        "{out}"
    );
    assert!(out.contains("old") && out.contains("not loaded"), "{out}");

    let (ok, out, err) = env.cmd(&["sync"]);
    assert!(ok, "{out}{err}");
    assert!(out.contains("installed at"), "{out}");
    let (ok, out, _) = env.cmd(&["sync"]);
    assert!(ok && out.contains("up to date"), "{out}");
    let (_, out, _) = env.cmd(&["list"]);
    assert!(out.contains("nord/night"), "{out}");
}

#[test]
fn local_plugin_development() {
    let env = Env::new();
    let fam = env.config().join("themes/nord");
    std::fs::create_dir_all(&fam).unwrap();
    std::fs::write(fam.join("theme.toml"), theme_toml()).unwrap();
    let dir = env.tmp.path().join("my-plugin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), PLUGIN).unwrap();
    std::fs::write(dir.join("index.js"), index("first")).unwrap();

    let (ok, out, err) = env.cmd(&["install", "./my-plugin", "--yes"]);
    assert!(ok, "{out}{err}");
    env.cmd(&["set", "nord/night"]);
    assert_eq!(env.out(), "first #1e1e2e");
    std::fs::write(dir.join("index.js"), index("edited")).unwrap();
    env.cmd(&["refresh"]);
    assert_eq!(env.out(), "edited #1e1e2e");

    let (ok, _, err) = env.cmd(&["install", "./my-plugin", "--yes"]);
    assert!(!ok && err.contains("already installed"), "{err}");

    std::fs::write(dir.join("plugin.toml"), PLUGIN.replace("writer", "other")).unwrap();
    let (ok, out, _) = env.cmd(&["refresh"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("\"other\"") && out.contains("\"writer\""),
        "{out}"
    );
}
