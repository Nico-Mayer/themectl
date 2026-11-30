use std::process::ExitCode;

use serde::Serialize;

use super::feedback;
use crate::core::apply::{self, Targets};
use crate::core::dirs::Dirs;
use crate::core::git;
use crate::core::lock::{self, Entry, Lock};
use crate::core::settings::Settings;
use crate::core::state::State;
use crate::core::store::Store;
use crate::plugin::manifest::Platform;
use crate::plugin::target::{self, RunOptions};

#[derive(Serialize)]
struct Report {
    config_folder: String,
    data_folder: String,
    current_theme: Option<String>,
    settings_error: Option<String>,
    lock_error: Option<String>,
    theme_error: Option<String>,
    duplicate_families: Vec<String>,
    not_installed: Vec<String>,
    missing_local_plugins: Vec<String>,
    behind_lock: Vec<String>,
    folders_without_lock_entry: Vec<String>,
    targets: Vec<TargetReport>,
}

#[derive(Serialize)]
struct TargetReport {
    name: String,
    source: String,
    enabled: bool,
    active: bool,
    checked: bool,
    check_error: Option<String>,
    supports_current_theme: Option<bool>,
    supports_error: Option<String>,
}

pub fn doctor(json: bool) -> anyhow::Result<ExitCode> {
    let dirs = Dirs::detect()?;
    let report = build(&dirs);
    let failed = report.settings_error.is_some()
        || report.lock_error.is_some()
        || report.theme_error.is_some();
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print(&report);
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn build(dirs: &Dirs) -> Report {
    let (settings, settings_error) = match Settings::load(&dirs.settings_file()) {
        Ok(s) => (s, None),
        Err(e) => (Settings::default(), Some(format!("{e:#}"))),
    };
    let (lock, lock_error) = match Lock::load(&dirs.lock_file()) {
        Ok(l) => (l, None),
        Err(e) => (Lock::default(), Some(format!("{e:#}"))),
    };
    let status = lock::status(dirs, &lock);
    let behind_lock = lock
        .entries()
        .filter_map(|(kind, name, entry)| match entry {
            Entry::Git { commit, .. } => {
                let dir = lock::clone_dir(dirs, kind, name);
                let head = git::head(&dir).ok()?;
                (head != *commit).then(|| format!("{kind} {name}"))
            }
            Entry::Path { .. } => None,
        })
        .collect();
    let store = Store::new(dirs, &lock);
    let state = State::load(&dirs.state_file()).unwrap_or_default();
    let (theme, theme_error) = match state.theme.as_deref().map(|id| store.resolve(id)) {
        Some(Ok(t)) => (Some(t), None),
        Some(Err(e)) => (None, Some(format!("{e:#}"))),
        None => (None, None),
    };

    let Targets {
        targets, sources, ..
    } = apply::targets(dirs, &lock);
    let opts = RunOptions {
        enabled: settings.plugins.as_deref(),
    };
    let diagnoses = match &theme {
        Some(theme) => feedback::wait("Checking plugins", || {
            target::diagnose(&targets, &opts, |name| {
                apply::input(name, theme, state.wallpaper.as_deref(), &settings, dirs)
            })
        }),
        None => Vec::new(),
    };

    let reports = targets
        .iter()
        .zip(sources)
        .map(|(t, source)| {
            let (enabled, active) = target::is_active(t.as_ref(), &opts);
            let diagnosis = diagnoses
                .iter()
                .find(|(n, _)| n == t.name())
                .map(|(_, d)| d);
            TargetReport {
                name: t.name().to_string(),
                source,
                enabled,
                active,
                checked: diagnosis.is_some(),
                check_error: diagnosis.and_then(|d| d.check.clone().err()),
                supports_current_theme: diagnosis.and_then(|d| d.supported.clone().ok()),
                supports_error: diagnosis.and_then(|d| d.supported.clone().err()),
            }
        })
        .collect();

    Report {
        config_folder: dirs.config.display().to_string(),
        data_folder: dirs.data.display().to_string(),
        current_theme: state.theme,
        settings_error,
        lock_error,
        theme_error,
        duplicate_families: store.duplicates(),
        not_installed: status
            .missing_git
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect(),
        missing_local_plugins: status
            .missing_path
            .iter()
            .map(|(n, p)| format!("{n} ({p})"))
            .collect(),
        behind_lock,
        folders_without_lock_entry: status
            .orphans
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
        targets: reports,
    }
}

fn print(r: &Report) {
    println!("Config folder  {}", r.config_folder);
    println!("Data folder    {}", r.data_folder);
    println!(
        "Current theme  {}",
        r.current_theme
            .as_deref()
            .unwrap_or("none (run `themectl set`)")
    );
    match &r.settings_error {
        Some(e) => println!("Settings       error: {e}"),
        None => println!("Settings       ok"),
    }
    match &r.lock_error {
        Some(e) => println!("Lockfile       error: {e}"),
        None => println!("Lockfile       ok"),
    }
    if let Some(e) = &r.theme_error {
        println!("Theme          error: {e}");
    }
    for name in &r.duplicate_families {
        println!(
            "Warning: theme family {name} exists in both theme folders; the one in the config folder is used"
        );
    }
    if !r.not_installed.is_empty() {
        println!(
            "Warning: not installed on this machine: {}; run `themectl sync`",
            r.not_installed.join(", ")
        );
    }
    if !r.behind_lock.is_empty() {
        println!(
            "Warning: not at the commit in themectl.lock: {}; run `themectl sync`",
            r.behind_lock.join(", ")
        );
    }
    for p in &r.missing_local_plugins {
        println!("Warning: local plugin is missing: {p}");
    }
    for p in &r.folders_without_lock_entry {
        println!("Warning: {p} has no entry in themectl.lock and is not loaded");
    }
    println!();
    if r.current_theme.is_none() || r.theme_error.is_some() {
        println!("Plugin checks need a current theme and were not run.");
    }
    let width = r.targets.iter().map(|t| t.name.len()).max().unwrap_or(0);
    for t in &r.targets {
        let status = if !t.enabled {
            "disabled in themectl.toml".to_string()
        } else if !t.active {
            format!("not available on {}", Platform::current())
        } else {
            let check = match (t.checked, &t.check_error) {
                (false, _) => "not checked".to_string(),
                (true, None) => "check ok".to_string(),
                (true, Some(e)) => format!("check failed: {e}"),
            };
            let supports = match t.supports_current_theme {
                Some(true) => ", supports the current theme",
                Some(false) => ", does not support the current theme",
                None => "",
            };
            format!("{check}{supports}")
        };
        println!("{:<width$}  {status}", t.name);
        println!("{:<width$}  from {}", "", t.source);
    }
}
