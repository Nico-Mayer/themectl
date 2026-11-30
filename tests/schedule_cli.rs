use std::path::PathBuf;

use assert_cmd::Command;

const PALETTE: &str = "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#cba6f7\"\nblack = \"#45475a\"\nred = \"#f38ba8\"\ngreen = \"#a6e3a1\"\nyellow = \"#f9e2af\"\nblue = \"#89b4fa\"\nmagenta = \"#f5c2e7\"\ncyan = \"#94e2d5\"\nwhite = \"#bac2de\"\nbright_black = \"#585b70\"\nbright_red = \"#f38ba8\"\nbright_green = \"#a6e3a1\"\nbright_yellow = \"#f9e2af\"\nbright_blue = \"#89b4fa\"\nbright_magenta = \"#f5c2e7\"\nbright_cyan = \"#94e2d5\"\nbright_white = \"#a6adc8\"\n";

const SCHEDULE: &str = "[schedule]\nlight = { at = \"07:00\", theme = \"cat/latte\" }\ndark = { at = \"19:00\", theme = \"random\" }\n";

struct Env {
    tmp: tempfile::TempDir,
}

impl Env {
    fn new(settings: &str) -> Self {
        let env = Self {
            tmp: tempfile::tempdir().unwrap(),
        };
        let fam = env.config().join("themes/cat");
        std::fs::create_dir_all(&fam).unwrap();
        std::fs::write(
            fam.join("theme.toml"),
            format!(
                "[defaults]\nappearance = \"dark\"\n\n[defaults.palette]\n{PALETTE}\n[variants.mocha]\n\n[variants.latte]\nappearance = \"light\"\n\n[variants.latte.palette]\nbackground = \"#eff1f5\"\nforeground = \"#4c4f69\"\n"
            ),
        )
        .unwrap();
        env.settings(settings);
        env
    }

    fn settings(&self, text: &str) {
        std::fs::write(
            self.config().join("themectl.toml"),
            format!("plugins = []\n\n{text}"),
        )
        .unwrap();
    }

    fn config(&self) -> PathBuf {
        self.tmp.path().join("config")
    }

    fn data(&self) -> PathBuf {
        self.tmp.path().join("data")
    }

    fn run(&self, now: &str, args: &[&str]) -> (bool, String, String) {
        let out = Command::cargo_bin("themectl")
            .unwrap()
            .args(args)
            .env("THEMECTL_CONFIG_DIR", self.config())
            .env("THEMECTL_DATA_DIR", self.data())
            .env("THEMECTL_CACHE_DIR", self.tmp.path().join("cache"))
            .env("THEMECTL_NOW", format!("{now}+01:00[Europe/Berlin]"))
            .env_remove("THEMECTL_LOG")
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn auto(&self, now: &str) -> (bool, String, String) {
        self.run(now, &["auto"])
    }

    fn state(&self) -> String {
        std::fs::read_to_string(self.data().join("state.toml")).unwrap_or_default()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.data().join("auto.log")).unwrap_or_default()
    }
}

#[test]
fn applies_once_per_slot_and_keeps_manual_set() {
    let env = Env::new(SCHEDULE);
    let (ok, out, err) = env.auto("2026-11-29T20:00:00");
    assert!(ok && out.is_empty(), "{out}{err}");
    assert!(
        env.state().contains("theme = \"cat/mocha\""),
        "{}",
        env.state()
    );
    assert!(
        env.state()
            .contains("slot_start = \"2026-11-29T18:00:00Z\""),
        "{}",
        env.state()
    );
    assert!(
        env.log()
            .contains("INFO applied cat/mocha for the dark slot"),
        "{}",
        env.log()
    );

    let lines = env.log().lines().count();
    let (ok, out, _) = env.auto("2026-11-29T20:30:00");
    assert!(ok && out.is_empty());
    assert_eq!(env.log().lines().count(), lines, "second run does nothing");

    let (ok, _, _) = env.run("2026-11-29T21:00:00", &["set", "cat/latte"]);
    assert!(ok);
    env.auto("2026-11-29T23:00:00");
    assert!(
        env.state().contains("theme = \"cat/latte\""),
        "manual set is kept"
    );
    assert!(env.state().contains("slot_start"), "set keeps the slot");

    env.auto("2026-11-30T07:05:00");
    assert!(env.state().contains("theme = \"cat/latte\""));
    env.run("2026-11-30T08:00:00", &["set", "cat/mocha"]);
    env.auto("2026-11-30T19:01:00");
    assert!(env.state().contains("theme = \"cat/mocha\""));
    assert!(
        env.state()
            .contains("slot_start = \"2026-11-30T18:00:00Z\""),
        "{}",
        env.state()
    );
}

#[test]
fn no_schedule_is_silent() {
    let env = Env::new("");
    let (ok, out, err) = env.auto("2026-11-29T20:00:00");
    assert!(ok && out.is_empty() && err.is_empty(), "{out}{err}");
    assert!(!env.data().join("auto.log").exists());
    assert!(env.state().is_empty());
}

#[test]
fn unresolvable_list_fails_without_recording() {
    let env = Env::new(&SCHEDULE.replace("\"random\"", "[\"gone/x\"]"));
    let (ok, out, _) = env.auto("2026-11-29T20:00:00");
    assert!(!ok && out.is_empty(), "{out}");
    assert!(!env.state().contains("slot_start"), "{}", env.state());
    let log = env.log();
    assert!(
        log.contains("WARN gone/x in schedule.dark.theme is skipped"),
        "{log}"
    );
    assert!(
        log.contains("ERROR no theme in schedule.dark.theme resolves"),
        "{log}"
    );
}

#[test]
fn broken_settings_are_logged() {
    let env = Env::new(&SCHEDULE.replace("07:00", "7am"));
    let (ok, out, _) = env.auto("2026-11-29T20:00:00");
    assert!(!ok && out.is_empty());
    let log = env.log();
    assert!(
        log.contains("ERROR") && log.contains("themectl.toml") && log.contains("schedule.light.at"),
        "{log}"
    );
}

#[test]
fn schedule_status_and_enable_without_schedule() {
    let env = Env::new("");
    let (ok, _, err) = env.run("2026-11-29T20:00:00", &["schedule", "enable"]);
    assert!(
        !ok && err.contains("has no [schedule]")
            && err.contains("light = {")
            && err.contains("themectl schedule enable"),
        "{err}"
    );
    for old in ["install", "uninstall"] {
        let (ok, _, err) = env.run("2026-11-29T20:00:00", &["schedule", old]);
        assert!(!ok && err.contains("unrecognized subcommand"), "{err}");
    }

    let (ok, json, err) = env.run("2026-11-29T20:00:00", &["schedule", "status", "--json"]);
    assert!(ok, "{err}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["schedule"], serde_json::Value::Null);

    env.settings(SCHEDULE);
    std::fs::create_dir_all(env.data()).unwrap();
    std::fs::write(
        env.data().join("auto.log"),
        "2026-11-29 19:00:00 ERROR wallpaper failed: denied\n",
    )
    .unwrap();
    let (ok, out, err) = env.run("2026-11-29T20:00:00", &["schedule", "status"]);
    assert!(ok, "{err}");
    assert!(out.contains("Light:    07:00 cat/latte"), "{out}");
    assert!(out.contains("Dark:     19:00 random"), "{out}");
    assert!(
        out.contains("Active:   dark since 2026-11-29 19:00"),
        "{out}"
    );
    assert!(out.contains("Next:     light at 2026-11-30 07:00"), "{out}");
    assert!(
        out.contains("Last run: 2026-11-29 19:00:00 ERROR wallpaper failed: denied"),
        "{out}"
    );
    if out.contains("not registered") {
        assert!(out.contains("themectl schedule enable"), "{out}");
    }

    let (ok, json, err) = env.run("2026-11-29T20:00:00", &["schedule", "status", "--json"]);
    assert!(ok, "{err}");
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    for key in [
        "registered",
        "binary",
        "binary_exists",
        "schedule",
        "last_error",
    ] {
        assert!(v.get(key).is_some(), "{key} in {json}");
    }
    assert_eq!(
        v["schedule"],
        serde_json::json!({
            "light": { "at": "07:00", "theme": "cat/latte" },
            "dark": { "at": "19:00", "theme": "random" },
            "active": { "appearance": "dark", "since": "2026-11-29T19:00:00+01:00" },
            "next": { "appearance": "light", "at": "2026-11-30T07:00:00+01:00" },
        })
    );
    assert_eq!(
        v["last_error"],
        "2026-11-29 19:00:00 ERROR wallpaper failed: denied"
    );

    env.settings(&SCHEDULE.replace("\"random\"", "[\"cat/mocha\", \"gone/x\"]"));
    let (_, json, _) = env.run("2026-11-29T20:00:00", &["schedule", "status", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        v["schedule"]["dark"]["theme"],
        serde_json::json!(["cat/mocha", "gone/x"])
    );
}
