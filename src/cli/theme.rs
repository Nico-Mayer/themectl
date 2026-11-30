use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, bail};
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{feedback, output};
use crate::core::apply;
use crate::core::dirs::Dirs;
use crate::core::lock::Lock;
use crate::core::settings::Settings;
use crate::core::state::State;
use crate::core::store::{Appearance, Store, Theme};
use crate::core::wallpaper;

#[derive(Args)]
pub struct AppearanceFilter {
    /// Only light themes
    #[arg(long, conflicts_with = "dark")]
    light: bool,
    /// Only dark themes
    #[arg(long)]
    dark: bool,
}

impl AppearanceFilter {
    fn get(&self) -> Option<Appearance> {
        match (self.light, self.dark) {
            (true, _) => Some(Appearance::Light),
            (_, true) => Some(Appearance::Dark),
            _ => None,
        }
    }
}

#[derive(Subcommand)]
pub enum WallpaperCommand {
    /// Set the wallpaper; `random` picks one, a picker opens without a file
    Set {
        /// Image file or `random`
        file: Option<PathBuf>,
    },
    /// List the wallpapers of a theme
    #[command(visible_alias = "ls")]
    List {
        /// Theme id (default: the current theme)
        id: Option<String>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
}

pub struct App {
    pub dirs: Dirs,
    pub settings: Settings,
    pub lock: Lock,
    pub verbose: bool,
}

impl App {
    pub fn load(verbose: bool) -> anyhow::Result<Self> {
        let dirs = Dirs::detect()?;
        let settings = Settings::load(&dirs.settings_file())?;
        let lock = Lock::load(&dirs.lock_file())?;
        Ok(Self {
            dirs,
            settings,
            lock,
            verbose,
        })
    }

    pub fn store(&self) -> Store {
        Store::new(&self.dirs, &self.lock)
    }

    pub fn state(&self) -> anyhow::Result<State> {
        State::load(&self.dirs.state_file())
    }

    fn current(&self) -> anyhow::Result<(State, Theme)> {
        let state = self.state()?;
        let Some(id) = state.theme.clone() else {
            bail!("no theme is set on this machine; run `themectl set` to choose one");
        };
        let theme = self.store().resolve(&id)?;
        Ok((state, theme))
    }

    fn run(&self, theme: &Theme, wallpaper: Option<PathBuf>) -> anyhow::Result<ExitCode> {
        let outcomes = feedback::wait(&format!("Applying {}", theme.id), || {
            apply::apply(&self.dirs, &self.settings, &self.lock, theme, wallpaper)
        })?;
        println!("Applied {}.", theme.id);
        if outcomes.is_empty() {
            println!("No plugin ran; run `themectl doctor` to see which ones are enabled.");
        }
        for line in output::outcome_lines(&outcomes, self.verbose) {
            println!("{line}");
        }
        Ok(if output::any_failed(&outcomes) {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        })
    }

    pub fn with_new_wallpaper(&self, theme: &Theme, current: Option<&Path>) -> Option<PathBuf> {
        wallpaper::pick(
            &wallpaper::candidates(theme, &self.dirs, &self.store()),
            current,
        )
    }
}

#[derive(Serialize)]
struct ListEntry<'a> {
    id: &'a str,
    family: &'a str,
    variant: &'a str,
    appearance: Appearance,
    current: bool,
}

pub fn list(app: &App, filter: &AppearanceFilter, json: bool) -> anyhow::Result<ExitCode> {
    let (themes, warnings) = app.store().list(filter.get());
    for w in &warnings {
        tracing::warn!("{w}");
    }
    let current = app.state()?.theme;
    let entries: Vec<_> = themes
        .iter()
        .map(|t| ListEntry {
            id: &t.id,
            family: &t.family,
            variant: &t.variant,
            appearance: t.appearance,
            current: current.as_deref() == Some(t.id.as_str()),
        })
        .collect();
    if json {
        println!("{}", serde_json::to_string_pretty(&entries)?);
        return Ok(ExitCode::SUCCESS);
    }
    if entries.is_empty() {
        let kind = filter.get().map(|a| format!("{a} ")).unwrap_or_default();
        println!(
            "No {kind}themes found. Add a theme family to {}.",
            app.dirs.own_themes().display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let width = entries.iter().map(|e| e.id.len()).max().unwrap_or(0).max(5);
    println!("{:<width$}  {:<10}  Current", "Theme", "Appearance");
    for e in entries {
        let mark = if e.current { "current" } else { "" };
        println!("{:<width$}  {:<10}  {mark}", e.id, e.appearance.to_string());
    }
    Ok(ExitCode::SUCCESS)
}

pub fn set(app: &App, id: Option<String>, filter: &AppearanceFilter) -> anyhow::Result<ExitCode> {
    let state = app.state()?;
    let theme = match id.as_deref() {
        Some("random") => app.store().random(filter.get(), state.theme.as_deref())?,
        Some(_) | None if filter.get().is_some() => {
            bail!("--light and --dark only work with `themectl set random`")
        }
        Some(id) => app.store().resolve(id)?,
        None => {
            if !output::interactive() {
                bail!(
                    "no theme given; run `themectl list` to see themes, then `themectl set <theme>`"
                );
            }
            let (mut themes, _) = app.store().list(None);
            if themes.is_empty() {
                bail!("no themes found; run `themectl list` to see themes");
            }
            let labels: Vec<_> = themes
                .iter()
                .map(|t| format!("{} ({})", t.id, t.appearance))
                .collect();
            match pick("Theme", &labels)? {
                Some(i) => themes.swap_remove(i),
                None => return Ok(ExitCode::SUCCESS),
            }
        }
    };
    let wallpaper = app.with_new_wallpaper(&theme, state.wallpaper.as_deref());
    app.run(&theme, wallpaper)
}

#[derive(Serialize)]
struct CurrentJson<'a> {
    id: &'a str,
    appearance: Appearance,
    wallpaper: Option<&'a Path>,
}

pub fn current(app: &App, json: bool) -> anyhow::Result<ExitCode> {
    let state = app.state()?;
    let Some(id) = state.theme.as_deref() else {
        eprintln!("No theme is set on this machine. Run `themectl set` to choose one.");
        return Ok(ExitCode::FAILURE);
    };
    if json {
        let theme = app.store().resolve(id)?;
        let out = CurrentJson {
            id,
            appearance: theme.appearance,
            wallpaper: state.wallpaper.as_deref(),
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!("{id}");
    }
    Ok(ExitCode::SUCCESS)
}

pub fn refresh(app: &App) -> anyhow::Result<ExitCode> {
    let (state, theme) = app.current()?;
    app.run(&theme, state.wallpaper)
}

#[derive(Serialize)]
struct WallpaperEntry<'a> {
    path: &'a Path,
}

pub fn wallpaper(app: &App, cmd: WallpaperCommand) -> anyhow::Result<ExitCode> {
    match cmd {
        WallpaperCommand::List { id, json } => {
            let theme = match id {
                Some(id) => app.store().resolve(&id)?,
                None => app.current()?.1,
            };
            let candidates = wallpaper::candidates(&theme, &app.dirs, &app.store());
            if json {
                let entries: Vec<_> = candidates
                    .iter()
                    .map(|path| WallpaperEntry { path })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&entries)?);
            } else {
                for path in candidates {
                    println!("{}", path.display());
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        WallpaperCommand::Set { file: None } => {
            if !output::interactive() {
                bail!(
                    "no wallpaper given; run `themectl wallpaper set random` or `themectl wallpaper set <file>`"
                );
            }
            let (_, theme) = app.current()?;
            let candidates = wallpaper::candidates(&theme, &app.dirs, &app.store());
            if candidates.is_empty() {
                bail!(
                    "theme {} has no wallpapers; run `themectl wallpaper set <file>` to use your own",
                    theme.id
                );
            }
            let labels: Vec<_> = candidates
                .iter()
                .map(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                })
                .collect();
            match pick("Wallpaper", &labels)? {
                Some(i) => app.run(&theme, Some(candidates[i].clone())),
                None => Ok(ExitCode::SUCCESS),
            }
        }
        WallpaperCommand::Set { file: Some(file) } if file.as_os_str() == "random" => {
            let (state, theme) = app.current()?;
            let Some(file) = app.with_new_wallpaper(&theme, state.wallpaper.as_deref()) else {
                bail!(
                    "theme {} has no wallpapers; run `themectl wallpaper set <file>` to use your own",
                    theme.id
                );
            };
            app.run(&theme, Some(file))
        }
        WallpaperCommand::Set { file: Some(file) } => {
            let (_, theme) = app.current()?;
            let file = std::path::absolute(&file)
                .ok()
                .filter(|p| p.is_file())
                .with_context(|| format!("wallpaper file {} not found", file.display()))?;
            app.run(&theme, Some(file))
        }
    }
}

/// Index of the chosen label, or `None` when the user cancels.
fn pick(title: &str, labels: &[String]) -> anyhow::Result<Option<usize>> {
    let options = labels
        .iter()
        .enumerate()
        .map(|(i, label)| demand::DemandOption::new(i).label(label))
        .collect();
    match demand::Select::new(title)
        .filterable(true)
        .filtering(true)
        .options(options)
        .run()
    {
        Ok(i) => Ok(Some(i)),
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Ok(None),
        Err(e) => Err(e).with_context(|| format!("{} picker failed", title.to_lowercase())),
    }
}
