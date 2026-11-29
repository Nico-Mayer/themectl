use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Subcommand;

use crate::plugin::host::JsHooks;
use crate::plugin::{manifest, target};

#[derive(Subcommand)]
pub enum PluginCommand {
    /// Check that a plugin directory is valid, without running it
    Check {
        /// Plugin directory
        dir: PathBuf,
    },
}

pub fn run(cmd: PluginCommand) -> anyhow::Result<ExitCode> {
    match cmd {
        PluginCommand::Check { dir } => Ok(check(&dir)),
    }
}

fn check(dir: &Path) -> ExitCode {
    let shown = dir.display();
    if !dir.is_dir() {
        eprintln!("Cannot check {shown}: it is not a directory.");
        return ExitCode::FAILURE;
    }
    let (name, problems) = problems(dir);
    let label = match &name {
        Some(name) => format!("Plugin \"{name}\" ({shown})"),
        None => format!("Plugin at {shown}"),
    };
    if problems.is_empty() {
        println!("{label} is valid.");
        return ExitCode::SUCCESS;
    }
    let count = problems.len();
    let noun = if count == 1 { "problem" } else { "problems" };
    eprintln!("{label} has {count} {noun}:");
    for problem in problems {
        eprintln!("  - {problem}");
    }
    ExitCode::FAILURE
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
