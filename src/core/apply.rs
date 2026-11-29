use std::path::{Path, PathBuf};

use super::dirs::Dirs;
use super::schema::{self, PluginSchemas};
use super::settings::{PaletteMode, Settings};
use super::state::State;
use super::store::Theme;
use crate::builtin;
use crate::plugin::host;
use crate::plugin::manifest::Platform;
use crate::plugin::target::{self, Ctx, Env, Input, Outcome, RunOptions, Target, ThemeInfo};

pub struct Targets {
    pub targets: Vec<Box<dyn Target>>,
    /// Per target: `builtin` or the plugin folder.
    pub sources: Vec<String>,
    pub schemas: Vec<PluginSchemas>,
}

/// Builtins first, then every plugin folder in `<data>/plugins/`, by name.
pub fn targets(dirs: &Dirs) -> Targets {
    let mut targets = builtin::targets();
    let mut sources = vec!["builtin".to_string(); targets.len()];
    let mut schemas = Vec::new();
    let mut plugin_dirs: Vec<PathBuf> = std::fs::read_dir(dirs.plugins())
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p.join("plugin.toml").is_file())
                .collect()
        })
        .unwrap_or_default();
    plugin_dirs.sort();
    for dir in plugin_dirs {
        let target = host::open(&dir);
        if targets.iter().any(|t| t.name() == target.name()) {
            tracing::warn!(
                "{} is skipped: another plugin is already named \"{}\"",
                dir.display(),
                target.name()
            );
            continue;
        }
        schemas.push(PluginSchemas::read(target.name(), &dir));
        sources.push(dir.display().to_string());
        targets.push(target);
    }
    Targets {
        targets,
        sources,
        schemas,
    }
}

/// Warns about names in the enable list that match no target.
pub fn unknown_enabled(settings: &Settings, targets: &[Box<dyn Target>]) -> Vec<String> {
    let Some(list) = &settings.plugins else {
        return Vec::new();
    };
    list.iter()
        .filter(|n| !targets.iter().any(|t| t.name() == n.as_str()))
        .map(|n| format!("plugin \"{n}\" in themectl.toml is not installed"))
        .collect()
}

/// The input one target gets for `theme`.
pub fn input(
    name: &str,
    theme: &Theme,
    wallpaper: Option<&Path>,
    settings: &Settings,
    dirs: &Dirs,
) -> Input {
    Input {
        ctx: Ctx {
            theme: ThemeInfo {
                family: theme.family.clone(),
                variant: theme.variant.clone(),
                appearance: theme.appearance.to_string(),
            },
            section: theme.sections.get(name).cloned(),
            palette: theme.palette.clone(),
            settings: settings.table(name),
            wallpaper: wallpaper.map(|p| p.display().to_string()),
            platform: Platform::current(),
        },
        palette_never: settings.palette_mode(name) == PaletteMode::Never,
        env: Env {
            assets: Some(dirs.assets()),
            theme_dirs: vec![theme.variant_dir(), theme.family_dir.clone()],
            theme_id: theme.id.clone(),
        },
    }
}

/// Applies `theme` with `wallpaper` to every enabled target and saves the
/// state, also when some targets failed.
pub fn apply(
    dirs: &Dirs,
    settings: &Settings,
    theme: &Theme,
    wallpaper: Option<PathBuf>,
) -> anyhow::Result<Vec<(String, Outcome)>> {
    for warning in &theme.warnings {
        tracing::warn!("{warning}");
    }
    let Targets {
        targets, schemas, ..
    } = targets(dirs);
    for warning in unknown_enabled(settings, &targets) {
        tracing::warn!("{warning}");
    }
    schema::write_generated(&dirs.config, &schemas, &builtin::NAMES)?;

    let opts = RunOptions {
        enabled: settings.plugins.as_deref(),
    };
    let outcomes = target::run_all(&targets, &opts, |name| {
        input(name, theme, wallpaper.as_deref(), settings, dirs)
    });

    State {
        theme: Some(theme.id.clone()),
        wallpaper,
    }
    .save(&dirs.state_file())?;
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::store::Store;
    use crate::core::store::tests::{catppuccin, write_family};

    pub fn install_example(dirs: &Dirs) {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/example-plugin");
        let dest = dirs.plugins().join("example-terminal");
        std::fs::create_dir_all(&dest).unwrap();
        for file in ["plugin.toml", "index.js"] {
            std::fs::copy(example.join(file), dest.join(file)).unwrap();
        }
    }

    #[test]
    fn applies_example_plugin_and_saves_state() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        install_example(&dirs);
        let out_dir = tmp.path().join("terminal");
        let settings = Settings::parse(&format!(
            "plugins = [\"example-terminal\", \"nope\"]\n[example-terminal]\nconfig_dir = {:?}\n",
            out_dir.display().to_string()
        ))
        .unwrap();
        let theme = Store::new(&dirs).resolve("catppuccin/latte").unwrap();
        let wall = tmp.path().join("a.png");

        let found = targets(&dirs);
        assert_eq!(unknown_enabled(&settings, &found.targets).len(), 1);
        assert_eq!(
            found.sources.last().unwrap(),
            &dirs
                .plugins()
                .join("example-terminal")
                .display()
                .to_string()
        );

        let out = apply(&dirs, &settings, &theme, Some(wall.clone())).unwrap();
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(
            matches!(&out[0].1, Outcome::Applied { changed } if changed.len() == 2),
            "{out:?}"
        );
        let theme_file = std::fs::read_to_string(out_dir.join("themes/themectl.toml")).unwrap();
        assert!(theme_file.contains("#eff1f5"), "{theme_file}");

        let state = State::load(&dirs.state_file()).unwrap();
        assert_eq!(state.theme.as_deref(), Some("catppuccin/latte"));
        assert_eq!(state.wallpaper, Some(wall));
        assert!(dirs.config.join("schemas/theme.schema.json").exists());
        assert!(dirs.config.join("themectl.d.ts").exists());
    }

    #[test]
    fn duplicate_plugin_names_run_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        install_example(&dirs);
        let copy = dirs.plugins().join("example-terminal-old");
        std::fs::create_dir_all(&copy).unwrap();
        for file in ["plugin.toml", "index.js"] {
            std::fs::copy(
                dirs.plugins().join("example-terminal").join(file),
                copy.join(file),
            )
            .unwrap();
        }
        let found = targets(&dirs);
        let names: Vec<_> = found
            .targets
            .iter()
            .filter(|t| t.name() == "example-terminal")
            .collect();
        assert_eq!(names.len(), 1);
        assert_eq!(found.schemas.len(), 1);
    }

    #[test]
    fn state_saved_on_partial_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let bad = dirs.plugins().join("bad");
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
        let settings = Settings::parse("plugins = [\"bad\"]").unwrap();
        let theme = Store::new(&dirs).resolve("catppuccin/mocha").unwrap();
        let out = apply(&dirs, &settings, &theme, None).unwrap();
        assert!(matches!(&out[0].1, Outcome::Failed { error } if error == "boom"));
        let state = State::load(&dirs.state_file()).unwrap();
        assert_eq!(state.theme.as_deref(), Some("catppuccin/mocha"));
    }
}
