use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Subcommand;
use serde::Serialize;

use crate::builtin;
use crate::core::dirs::Dirs;
use crate::core::install::short;
use crate::core::lock::{self, Entry, Kind, Lock};

use crate::plugin::host::JsHooks;
use crate::plugin::{manifest, target};

#[derive(Subcommand)]
pub enum PluginCommand {
    /// Check that a plugin directory is valid, without running it
    Check {
        /// Plugin directory
        dir: PathBuf,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// List builtins and installed plugins
    #[command(visible_alias = "ls")]
    List {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
}

pub fn run(cmd: PluginCommand) -> anyhow::Result<ExitCode> {
    match cmd {
        PluginCommand::Check { dir, json } => check(&dir, json),
        PluginCommand::List { json } => list(json),
    }
}

#[derive(Serialize)]
struct Row {
    name: String,
    version: Option<String>,
    source: String,
    missing: bool,
    #[serde(skip)]
    git: bool,
}

fn list(json: bool) -> anyhow::Result<ExitCode> {
    let dirs = Dirs::detect()?;
    let lock = Lock::load(&dirs.lock_file())?;
    let mut rows: Vec<Row> = builtin::NAMES
        .iter()
        .map(|n| Row {
            name: n.to_string(),
            version: None,
            source: "builtin".into(),
            missing: false,
            git: false,
        })
        .collect();
    for (name, entry) in &lock.plugins {
        let root = lock::root(&dirs, Kind::Plugin, name, entry).ok();
        let found = root.as_ref().filter(|r| r.join("plugin.toml").is_file());
        rows.push(Row {
            name: name.clone(),
            version: found
                .and_then(|r| manifest::read(r).ok())
                .and_then(|m| m.version),
            source: match entry {
                Entry::Git { url, commit, .. } => format!("{url} @ {}", short(commit)),
                Entry::Path { path } => path.clone(),
            },
            missing: found.is_none(),
            git: matches!(entry, Entry::Git { .. }),
        });
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(ExitCode::SUCCESS);
    }
    let width = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    let mut missing_git = false;
    for r in &rows {
        let version = r.version.as_deref().unwrap_or("-");
        let mark = if r.missing {
            "  (missing on this machine)"
        } else {
            ""
        };
        println!("{:<width$}  {version:<8}  {}{mark}", r.name, r.source);
        missing_git |= r.missing && r.git;
    }
    if missing_git {
        println!("Run `themectl sync` to install the missing plugins.");
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Serialize)]
struct CheckJson<'a> {
    name: Option<&'a str>,
    dir: &'a Path,
    valid: bool,
    problems: &'a [String],
}

fn check(dir: &Path, json: bool) -> anyhow::Result<ExitCode> {
    let shown = dir.display();
    if !dir.is_dir() {
        eprintln!("Cannot check {shown}: it is not a directory.");
        return Ok(ExitCode::FAILURE);
    }
    let (name, problems) = problems(dir);
    if json {
        let out = CheckJson {
            name: name.as_deref(),
            dir,
            valid: problems.is_empty(),
            problems: &problems,
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(if out.valid {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let label = match &name {
        Some(name) => format!("Plugin \"{name}\" ({shown})"),
        None => format!("Plugin at {shown}"),
    };
    if problems.is_empty() {
        println!("{label} is valid.");
        return Ok(ExitCode::SUCCESS);
    }
    let count = problems.len();
    let noun = if count == 1 { "problem" } else { "problems" };
    eprintln!("{label} has {count} {noun}:");
    for problem in problems {
        eprintln!("  - {problem}");
    }
    Ok(ExitCode::FAILURE)
}

fn problems(dir: &Path) -> (Option<String>, Vec<String>) {
    let mut problems = manifest::check_layout(dir);
    let mut name = None;
    if let Ok(text) = std::fs::read_to_string(dir.join("plugin.toml")) {
        match manifest::parse_strict(&text) {
            Ok(m) => name = Some(m.name),
            Err(mut errs) => problems.append(&mut errs),
        }
    }
    if dir.join("index.js").is_file() {
        let abs = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let deadline = Instant::now() + target::HOOK_TIMEOUT;
        let plugin_name = name.clone().unwrap_or_else(|| "plugin".into());
        match JsHooks::load(&abs, &plugin_name, &Default::default(), deadline) {
            Ok(hooks) => problems.extend(hooks.export_problems()),
            Err(e) => problems.push(format!("index.js does not load: {e:#}")),
        }
    }
    (name, problems)
}
