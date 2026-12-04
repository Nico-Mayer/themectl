use std::path::{Path, PathBuf};

use assert_cmd::Command;

const PALETTE: &str = "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#cba6f7\"\nblack = \"#45475a\"\nred = \"#f38ba8\"\ngreen = \"#a6e3a1\"\nyellow = \"#f9e2af\"\nblue = \"#89b4fa\"\nmagenta = \"#f5c2e7\"\ncyan = \"#94e2d5\"\nwhite = \"#bac2de\"\nbright_black = \"#585b70\"\nbright_red = \"#f38ba8\"\nbright_green = \"#a6e3a1\"\nbright_yellow = \"#f9e2af\"\nbright_blue = \"#89b4fa\"\nbright_magenta = \"#f5c2e7\"\nbright_cyan = \"#94e2d5\"\nbright_white = \"#a6adc8\"\n";

struct Env {
    tmp: tempfile::TempDir,
}

impl Env {
    /// A config with one theme with variants and the example plugin. The enable
    /// list leaves out the builtins so tests never touch the real desktop.
    fn new() -> Self {
        let env = Self {
            tmp: tempfile::tempdir().unwrap(),
        };
        let theme = env.config().join("themes/catppuccin");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(
            theme.join("theme.toml"),
            format!(
                "appearance = \"dark\"\n\n[palette]\n{PALETTE}\n[variants.mocha]\n\n[variants.frappe]\n\n[variants.latte]\nappearance = \"light\"\n\n[variants.latte.palette]\nbackground = \"#eff1f5\"\nforeground = \"#4c4f69\"\n"
            ),
        )
        .unwrap();
        let plugin = env.data().join("plugins/example-terminal");
        std::fs::create_dir_all(&plugin).unwrap();
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/example-plugin");
        for file in ["plugin.toml", "index.js"] {
            std::fs::copy(example.join(file), plugin.join(file)).unwrap();
        }
        env.settings("");
        env.lock(&[]);
        env
    }

    /// Writes `themectl.lock` with the example plugin, the given plugins
    /// (folders in the data folder) and the given cloned themes.
    fn lock(&self, entries: &[(&str, &str)]) {
        let mut text = String::new();
        let git = |kind: &str, name: &str| {
            format!(
                "[{kind}.{name}]
url = \"https://example.com/{name}\"
commit = \"0123456789abcdef0123456789abcdef01234567\"

"
            )
        };
        text += &git("plugins", "example-terminal");
        for (kind, name) in entries {
            text += &git(kind, name);
        }
        std::fs::write(self.config().join("themectl.lock"), text).unwrap();
    }

    fn config(&self) -> PathBuf {
        self.tmp.path().join("config")
    }

    fn data(&self) -> PathBuf {
        self.tmp.path().join("data")
    }

    fn terminal(&self) -> PathBuf {
        self.tmp.path().join("terminal")
    }

    fn settings(&self, extra_plugins: &str) {
        let text = format!(
            "plugins = [\"example-terminal\"{extra_plugins}]\n\n[example-terminal]\nconfig_dir = {:?}\n",
            self.terminal().display().to_string()
        );
        std::fs::write(self.config().join("themectl.toml"), text).unwrap();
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

    fn state(&self) -> String {
        std::fs::read_to_string(self.data().join("state.toml")).unwrap_or_default()
    }
}

#[test]
fn list_and_current() {
    let env = Env::new();
    let (ok, _, err) = env.cmd(&["current"]);
    assert!(!ok && err.contains("themectl set"), "{err}");

    let (ok, out, _) = env.cmd(&["list"]);
    assert!(
        ok && out.contains("catppuccin:latte") && out.contains("light"),
        "{out}"
    );

    let (ok, json, _) = env.cmd(&["ls", "--light", "--json"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(v[0]["id"], "catppuccin:latte");
    assert_eq!(v[0]["current"], false);
    let keys: Vec<_> = v[0].as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["appearance", "current", "id"]);

    std::fs::remove_dir_all(env.config().join("themes")).unwrap();
    let (_, out, _) = env.cmd(&["list", "--light"]);
    assert!(out.contains("No light themes found"), "{out}");
}

#[test]
fn set_theme() {
    let env = Env::new();
    let (ok, out, err) = env.cmd(&["set", "catppuccin:latte"]);
    assert!(ok, "{out}{err}");
    assert!(out.contains("Applied catppuccin:latte."), "{out}");
    assert!(out.contains("example-terminal  updated"), "{out}");
    assert!(env.terminal().join("themes/themectl.toml").is_file());
    assert!(env.state().contains("catppuccin:latte"));

    let (_, out, _) = env.cmd(&["current"]);
    assert_eq!(out.trim(), "catppuccin:latte");
    let (_, json, _) = env.cmd(&["current", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["appearance"], "light");

    let (_, out, _) = env.cmd(&["list"]);
    let line = out
        .lines()
        .find(|l| l.starts_with("catppuccin:latte"))
        .unwrap();
    assert!(line.ends_with("current"), "{out}");

    let (ok, out, _) = env.cmd(&["set", "catppuccin:latte"]);
    assert!(ok && out.contains("example-terminal  unchanged"), "{out}");

    for alias in ["use", "apply"] {
        let (ok, _, err) = env.cmd(&[alias, "catppuccin:mocha"]);
        assert!(!ok && err.contains("unrecognized subcommand"), "{err}");
    }
    assert!(env.state().contains("catppuccin:latte"));

    let (ok, _, err) = env.cmd(&["list", "-l"]);
    assert!(!ok && err.contains("unexpected argument"), "{err}");
}

#[test]
fn set_errors() {
    let env = Env::new();
    let (ok, _, err) = env.cmd(&["set", "nope:x"]);
    assert!(
        !ok && err.contains("nope:x") && err.contains("themectl list"),
        "{err}"
    );
    assert!(env.state().is_empty());

    let (ok, _, err) = env.cmd(&["set", "catppuccin/latte"]);
    assert!(
        !ok && err.contains("catppuccin/latte") && err.contains("themectl list"),
        "{err}"
    );
    assert!(env.state().is_empty());

    let (ok, _, err) = env.cmd(&["set"]);
    assert!(!ok && err.contains("themectl list"), "{err}");

    let (ok, _, err) = env.cmd(&["set", "catppuccin:latte", "--dark"]);
    assert!(!ok && err.contains("set random"), "{err}");
}

#[test]
fn set_random() {
    let env = Env::new();
    env.cmd(&["set", "catppuccin:mocha"]);
    let (ok, out, _) = env.cmd(&["set", "random", "--dark"]);
    assert!(ok, "{out}");
    assert!(out.contains("Applied catppuccin:frappe."), "{out}");
}

#[test]
fn partial_failure_exits_1() {
    let env = Env::new();
    let bad = env.data().join("plugins/bad");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(
        bad.join("plugin.toml"),
        "name = \"bad\"\napi = 1\ndescription = \"x\"\npalette = true\n",
    )
    .unwrap();
    std::fs::write(
        bad.join("index.js"),
        "export function apply() { throw new Error('boom'); }",
    )
    .unwrap();
    env.settings(", \"bad\", \"nope\"");
    env.lock(&[("plugins", "bad")]);
    let (ok, out, err) = env.cmd(&["set", "catppuccin:mocha"]);
    assert!(!ok);
    assert!(out.contains("bad               failed: boom"), "{out}");
    assert!(out.contains("example-terminal  updated"), "{out}");
    assert!(
        err.contains("\"nope\"") && err.contains("not installed"),
        "{err}"
    );
    assert!(env.state().contains("catppuccin:mocha"));
}

#[test]
fn refresh_keeps_wallpaper() {
    let env = Env::new();
    let walls = env.config().join("themes/catppuccin/wallpaper");
    std::fs::create_dir_all(&walls).unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        std::fs::write(walls.join(name), "x").unwrap();
    }
    env.cmd(&["set", "catppuccin:mocha"]);
    let before = env.state();
    assert!(before.contains("wallpaper"), "{before}");
    let (ok, out, _) = env.cmd(&["refresh"]);
    assert!(ok, "{out}");
    assert_eq!(env.state(), before);

    let (ok, out, _) = env.cmd(&["wallpaper", "list"]);
    assert!(ok && out.lines().count() == 3, "{out}");
    let (ok, ls, _) = env.cmd(&["wallpaper", "ls", "catppuccin:mocha"]);
    assert!(ok);
    assert_eq!(ls, out);
    let (ok, json, _) = env.cmd(&["wallpaper", "list", "--json"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let paths: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, out.lines().collect::<Vec<_>>());

    let (ok, _, _) = env.cmd(&["wallpaper", "set", "random"]);
    assert!(ok);
    assert_ne!(env.state(), before);

    let (ok, _, err) = env.cmd(&["wallpaper", "set", "--random"]);
    assert!(!ok && err.contains("unexpected argument"), "{err}");
}

#[test]
fn wallpaper_set_random() {
    let env = Env::new();
    let (ok, json, _) = env.cmd(&["wallpaper", "list", "catppuccin:mocha", "--json"]);
    assert!(ok);
    assert_eq!(json.trim(), "[]");

    env.cmd(&["set", "catppuccin:mocha"]);
    let (ok, _, err) = env.cmd(&["wallpaper", "set", "random"]);
    assert!(!ok && err.contains("wallpaper set <file>"), "{err}");

    let walls = env.config().join("themes/catppuccin/wallpaper");
    std::fs::create_dir_all(&walls).unwrap();
    for name in ["a.png", "b.png"] {
        std::fs::write(walls.join(name), "x").unwrap();
    }
    let current = |env: &Env| {
        let (_, json, _) = env.cmd(&["current", "--json"]);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v["wallpaper"].as_str().unwrap().to_string()
    };
    env.cmd(&["wallpaper", "set", "random"]);
    let first = current(&env);
    for _ in 0..3 {
        let (ok, _, _) = env.cmd(&["wallpaper", "set", "random"]);
        assert!(ok);
        let next = current(&env);
        assert_ne!(next, first);
        let (ok, _, _) = env.cmd(&["wallpaper", "set", "random"]);
        assert!(ok);
        assert_eq!(current(&env), first);
    }

    std::fs::write(env.tmp.path().join("random"), "x").unwrap();
    let (ok, out, err) = env.cmd(&["wallpaper", "set", "./random"]);
    assert!(ok, "{out}{err}");
    assert_eq!(
        Path::new(&current(&env)).file_name().unwrap(),
        "random",
        "the file, not a candidate"
    );
}

#[test]
fn wallpaper_set_file() {
    let env = Env::new();
    env.cmd(&["set", "catppuccin:mocha"]);
    std::fs::write(env.tmp.path().join("x.png"), "x").unwrap();
    let (ok, out, err) = env.cmd(&["wallpaper", "set", "x.png"]);
    assert!(ok, "{out}{err}");
    let state = env.state();
    let abs = env.tmp.path().join("x.png").display().to_string();
    assert!(state.contains(&abs), "{state}");

    let (ok, _, err) = env.cmd(&["wallpaper", "set", "missing.png"]);
    assert!(!ok && err.contains("missing.png"), "{err}");

    let (ok, _, err) = env.cmd(&["wallpaper", "set"]);
    assert!(
        !ok && err.contains("themectl wallpaper set random"),
        "{err}"
    );

    let before = env.state();
    let (ok, _, err) = env.cmd(&["wallpaper"]);
    assert!(
        !ok && err.contains("Usage:") && err.contains("set") && err.contains("list"),
        "{err}"
    );
    assert_eq!(env.state(), before);
}

#[test]
fn doctor_reports_plugins() {
    let env = Env::new();
    let sick = env.data().join("plugins/sick");
    std::fs::create_dir_all(&sick).unwrap();
    std::fs::write(
        sick.join("plugin.toml"),
        "name = \"sick\"\napi = 1\ndescription = \"x\"\n",
    )
    .unwrap();
    std::fs::write(
        sick.join("index.js"),
        "export function check() { throw 'sick is not installed'; } export function apply() { throw 'ran'; } export function reset() { throw 'ran'; }",
    )
    .unwrap();
    let cloned = env.data().join("themes/catppuccin");
    std::fs::create_dir_all(&cloned).unwrap();
    std::fs::copy(
        env.config().join("themes/catppuccin/theme.toml"),
        cloned.join("theme.toml"),
    )
    .unwrap();
    env.settings(", \"sick\"");
    env.lock(&[("plugins", "sick"), ("themes", "catppuccin")]);

    let (ok, out, _) = env.cmd(&["doctor"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("not checked") || out.contains("were not run"),
        "{out}"
    );

    env.cmd(&["set", "catppuccin:mocha"]);
    let (ok, out, _) = env.cmd(&["doctor"]);
    assert!(ok, "{out}");
    assert!(out.contains("check failed: sick is not installed"), "{out}");
    assert!(
        out.contains("catppuccin exists in both theme folders"),
        "{out}"
    );
    assert!(out.contains("disabled in themectl.toml"), "{out}");

    let (ok, json, _) = env.cmd(&["doctor", "--json"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["current_theme"], "catppuccin:mocha");
    assert_eq!(v["duplicate_themes"][0], "catppuccin");
    let sick = v["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "sick")
        .unwrap();
    assert_eq!(sick["checked"], true);
    assert_eq!(sick["check_error"], "sick is not installed");
    let example = v["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "example-terminal")
        .unwrap();
    assert_eq!(example["check_error"], serde_json::Value::Null);
    assert_eq!(example["supports_current_theme"], true);
}

#[test]
fn cache_clear() {
    let env = Env::new();
    let assets = env.tmp.path().join("cache/assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::write(assets.join("x.png"), "x").unwrap();
    let (ok, out, _) = env.cmd(&["cache", "clear"]);
    assert!(ok && out.contains("Deleted"), "{out}");
    assert!(!assets.exists());
    let (_, out, _) = env.cmd(&["cache", "clear"]);
    assert!(out.contains("No downloaded assets"), "{out}");
}

#[test]
fn completions_fish() {
    let env = Env::new();
    let (ok, out, _) = env.cmd(&["completions", "fish"]);
    assert!(ok && out.contains("complete -c themectl"), "{out}");
}

#[test]
fn set_warns_about_missing_lock_entries() {
    let env = Env::new();
    env.lock(&[("plugins", "ghost"), ("themes", "nord")]);
    let lock = env.config().join("themectl.lock");
    let mut text = std::fs::read_to_string(&lock).unwrap();
    text += "[plugins.mine]\npath = \"~/no/such/plugin\"\n";
    std::fs::write(&lock, text).unwrap();

    let (ok, out, err) = env.cmd(&["set", "catppuccin:mocha"]);
    assert!(ok, "{out}{err}");
    assert_eq!(err.matches("themectl sync").count(), 1, "{err}");
    assert!(
        err.contains("plugin ghost") && err.contains("theme nord"),
        "{err}"
    );
    let local = err.lines().find(|l| l.contains("mine")).unwrap();
    assert!(!local.contains("sync"), "{err}");
}

#[test]
fn broken_lockfile_stops_commands() {
    let env = Env::new();
    std::fs::write(env.config().join("themectl.lock"), "<<<<<<< HEAD\n").unwrap();
    for args in [&["set", "catppuccin:mocha"][..], &["list"]] {
        let (ok, _, err) = env.cmd(args);
        assert!(!ok && err.contains("themectl.lock"), "{err}");
    }
    let (ok, out, _) = env.cmd(&["doctor"]);
    assert!(!ok && out.contains("Lockfile       error"), "{out}");
}

#[test]
fn doctor_names_an_old_current_id() {
    let env = Env::new();
    std::fs::create_dir_all(env.data()).unwrap();
    std::fs::write(
        env.data().join("state.toml"),
        "theme = \"catppuccin/latte\"\n",
    )
    .unwrap();
    let (_, json, _) = env.cmd(&["doctor", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["current_theme"], "catppuccin/latte");
    let error = v["theme_error"].as_str().unwrap();
    assert!(error.contains("catppuccin/latte"), "{error}");
    let (_, out, _) = env.cmd(&["doctor"]);
    assert!(out.contains("catppuccin/latte"), "{out}");
}
