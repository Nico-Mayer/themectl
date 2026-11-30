use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, bail};
use clap::Subcommand;
use jiff::ZonedDateTime;
use serde::Serialize;

use super::theme::App;
use crate::core::apply;
use crate::core::dirs::Dirs;
use crate::core::job;
use crate::core::schedule::{self, Choice, Schedule, Slot};
use crate::core::store::Appearance;
use crate::plugin::target::Outcome;

#[derive(Subcommand)]
pub enum ScheduleCommand {
    /// Run `themectl auto` every 5 minutes and at login
    Enable,
    /// Stop running `themectl auto` in the background
    Disable,
    /// Show the job, the slots and the last error
    Status {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
}

const LOG_LIMIT: u64 = 256 * 1024;

const EXAMPLE: &str = "[schedule]\nlight = { at = \"07:00\", theme = \"random\" }\ndark = { at = \"19:00\", theme = \"random\" }";

fn log_path(dirs: &Dirs) -> PathBuf {
    dirs.data.join("auto.log")
}

/// A writer for `auto.log` that creates the file only when something is
/// logged, and starts it over once it is too big.
pub fn log_writer() -> Option<impl Fn() -> Box<dyn Write> + Send + Sync + 'static> {
    let path = log_path(&Dirs::detect().ok()?);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        let _ = std::fs::remove_file(&path);
    }
    Some(move || -> Box<dyn Write> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(file) => Box::new(file),
            Err(_) => Box::new(std::io::sink()),
        }
    })
}

fn now() -> anyhow::Result<ZonedDateTime> {
    match std::env::var("THEMECTL_NOW") {
        Ok(text) => text.parse().context("invalid THEMECTL_NOW"),
        Err(_) => Ok(ZonedDateTime::now()),
    }
}

pub fn auto(verbose: bool) -> anyhow::Result<ExitCode> {
    let app = App::load(verbose)?;
    let Some(schedule) = &app.settings.schedule else {
        return Ok(ExitCode::SUCCESS);
    };
    let now = now()?;
    let active = schedule.active(&now)?;
    let state = app.state()?;
    if !schedule::needs_apply(active.start.timestamp(), state.slot_start, now.timestamp()) {
        return Ok(ExitCode::SUCCESS);
    }
    let slot = schedule.slot(active.appearance);
    let theme = schedule::choose(
        &app.store(),
        &slot.theme,
        active.appearance,
        state.theme.as_deref(),
    )?;
    let wallpaper = app.with_new_wallpaper(&theme, state.wallpaper.as_deref());
    let outcomes = apply::apply(&app.dirs, &app.settings, &app.lock, &theme, wallpaper)?;
    let mut state = app.state()?;
    state.slot_start = Some(active.start.timestamp());
    state.save(&app.dirs.state_file())?;
    tracing::info!("applied {} for the {} slot", theme.id, active.appearance);
    let mut failed = false;
    for (name, outcome) in &outcomes {
        if let Outcome::Failed { error } = outcome {
            tracing::error!("{name} failed: {error}");
            failed = true;
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

pub fn run(cmd: ScheduleCommand) -> anyhow::Result<ExitCode> {
    match cmd {
        ScheduleCommand::Enable => enable(),
        ScheduleCommand::Disable => disable(),
        ScheduleCommand::Status { json } => status(json),
    }
}

fn enable() -> anyhow::Result<ExitCode> {
    let app = App::load(false)?;
    if app.settings.schedule.is_none() {
        bail!(
            "{} has no [schedule]; add one like this, then run `themectl schedule enable` again:\n\n{EXAMPLE}",
            app.dirs.settings_file().display()
        );
    }
    let overrides: Vec<_> = [
        "THEMECTL_CONFIG_DIR",
        "THEMECTL_DATA_DIR",
        "THEMECTL_CACHE_DIR",
    ]
    .into_iter()
    .filter(|v| std::env::var_os(v).is_some())
    .collect();
    if !overrides.is_empty() {
        tracing::warn!(
            "the job does not see {} from this shell and uses the default folders",
            overrides.join(", ")
        );
    }
    let exe = std::env::current_exe().context("cannot find the themectl binary")?;
    job::install(&exe)?;
    println!(
        "Registered the {}: it runs `{} auto` every 5 minutes and at login.",
        job::description(),
        exe.display()
    );
    if cfg!(target_os = "macos") {
        println!(
            "macOS may ask whether themectl may control System Events; allow it so the appearance can switch."
        );
    }
    println!(
        "Errors go to {}; see them with `themectl schedule status`.",
        log_path(&app.dirs).display()
    );
    Ok(ExitCode::SUCCESS)
}

fn disable() -> anyhow::Result<ExitCode> {
    if job::uninstall()? {
        println!("Removed the {}.", job::description());
    } else {
        println!("No schedule job is registered.");
    }
    Ok(ExitCode::SUCCESS)
}

fn status(json: bool) -> anyhow::Result<ExitCode> {
    let app = App::load(false)?;
    let job = job::status()?;
    if json {
        let out = StatusJson {
            registered: job.registered,
            binary_exists: job.exe.as_deref().is_some_and(Path::exists),
            binary: job.exe,
            schedule: app
                .settings
                .schedule
                .as_ref()
                .map(SlotsJson::new)
                .transpose()?,
            last_error: last_error(&log_path(&app.dirs)),
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(ExitCode::SUCCESS);
    }
    if job.registered {
        println!("Job:      registered ({})", job::description());
    } else {
        println!("Job:      not registered; run `themectl schedule enable`");
    }
    if let Some(exe) = &job.exe {
        if exe.exists() {
            println!("Runs:     {}", exe.display());
        } else {
            println!(
                "Runs:     {} (missing; run `themectl schedule enable` again)",
                exe.display()
            );
        }
    }
    match &app.settings.schedule {
        Some(schedule) => print_slots(schedule)?,
        None => println!(
            "Schedule: none in {}; add [schedule] to use it",
            app.dirs.settings_file().display()
        ),
    }
    if let Some(line) = last_error(&log_path(&app.dirs)) {
        println!("Last run: {line}");
    }
    Ok(ExitCode::SUCCESS)
}

fn print_slots(schedule: &Schedule) -> anyhow::Result<()> {
    let now = now()?;
    let active = schedule.active(&now)?;
    let next = schedule.next(&now)?;
    println!(
        "Light:    {} {}",
        time(&schedule.light.at),
        schedule.light.theme
    );
    println!(
        "Dark:     {} {}",
        time(&schedule.dark.at),
        schedule.dark.theme
    );
    println!(
        "Active:   {} since {}",
        active.appearance,
        active.start.strftime("%Y-%m-%d %H:%M")
    );
    println!(
        "Next:     {} at {}",
        next.appearance,
        next.start.strftime("%Y-%m-%d %H:%M")
    );
    Ok(())
}

#[derive(Serialize)]
struct StatusJson {
    registered: bool,
    binary: Option<PathBuf>,
    binary_exists: bool,
    schedule: Option<SlotsJson>,
    last_error: Option<String>,
}

#[derive(Serialize)]
struct SlotsJson {
    light: SlotJson,
    dark: SlotJson,
    active: ActiveJson,
    next: NextJson,
}

#[derive(Serialize)]
struct SlotJson {
    at: String,
    theme: serde_json::Value,
}

#[derive(Serialize)]
struct ActiveJson {
    appearance: Appearance,
    since: String,
}

#[derive(Serialize)]
struct NextJson {
    appearance: Appearance,
    at: String,
}

impl SlotsJson {
    fn new(schedule: &Schedule) -> anyhow::Result<Self> {
        let now = now()?;
        let active = schedule.active(&now)?;
        let next = schedule.next(&now)?;
        let slot = |slot: &Slot| SlotJson {
            at: time(&slot.at),
            theme: match &slot.theme {
                Choice::List(ids) => serde_json::json!(ids),
                other => serde_json::json!(other.to_string()),
            },
        };
        let stamp = |t: &ZonedDateTime| t.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string();
        Ok(Self {
            light: slot(&schedule.light),
            dark: slot(&schedule.dark),
            active: ActiveJson {
                appearance: active.appearance,
                since: stamp(&active.start),
            },
            next: NextJson {
                appearance: next.appearance,
                at: stamp(&next.start),
            },
        })
    }
}

fn time(t: &jiff::civil::Time) -> String {
    t.strftime("%H:%M").to_string()
}

/// The last line of `auto.log` when it reports an error.
fn last_error(log: &Path) -> Option<String> {
    let text = std::fs::read_to_string(log).ok()?;
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    line.contains(" ERROR ").then(|| line.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_error_only_when_the_last_line_failed() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("auto.log");
        assert_eq!(last_error(&log), None);
        std::fs::write(&log, "2026-11-29 19:00:00 ERROR wallpaper failed: x\n").unwrap();
        assert!(last_error(&log).unwrap().contains("wallpaper failed"));
        std::fs::write(
            &log,
            "2026-11-29 19:00:00 ERROR x\n2026-11-30 07:00:00  INFO applied a/b for the light slot\n",
        )
        .unwrap();
        assert_eq!(last_error(&log), None);
    }
}
