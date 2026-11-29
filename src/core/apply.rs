use std::path::{Path, PathBuf};

use super::dirs::Dirs;
use super::lock::{self, Entry, Kind, Lock};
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

/// Builtins first, then every installed plugin from the lockfile, by name.
/// Entries without their folder are left out; `lock::status` reports them.
pub fn targets(dirs: &Dirs, lock: &Lock) -> Targets {
    let mut targets = builtin::targets();
    let mut sources = vec!["builtin".to_string(); targets.len()];
    let mut schemas = Vec::new();
    for (name, entry) in &lock.plugins {
        let root = match lock::root(dirs, Kind::Plugin, name, entry) {
            Ok(root) if root.join("plugin.toml").is_file() => root,
            Ok(_) => continue,
            Err(e) => {
                targets.push(host::broken(name, format!("{e:#}")));
                sources.push(String::new());
                continue;
            }
        };
        let source = match entry {
            Entry::Git { url, commit, .. } => format!("{url} @ {}", super::install::short(commit)),
            Entry::Path { path } => path.clone(),
        };
        let target = host::open(&root);
        let target = if target.name() == name {
            schemas.push(PluginSchemas::read(name, &root));
            target
        } else {
            host::broken(
                name,
                format!(
                    "plugin.toml says \"{}\", but it is installed as \"{name}\"; run `themectl uninstall {name}` and install it again",
                    target.name()
                ),
            )
        };
        targets.push(target);
        sources.push(source);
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
    lock: &Lock,
    theme: &Theme,
    wallpaper: Option<PathBuf>,
) -> anyhow::Result<Vec<(String, Outcome)>> {
    for warning in &theme.warnings {
        tracing::warn!("{warning}");
    }
    let Targets {
        targets, schemas, ..
    } = targets(dirs, lock);
    for warning in lock::status(dirs, lock).warnings() {
        tracing::warn!("{warning}");
    }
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

    let mut state = State::load(&dirs.state_file()).unwrap_or_default();
    state.theme = Some(theme.id.clone());
    state.wallpaper = wallpaper;
    state.save(&dirs.state_file())?;
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::store::Store;
    use crate::core::store::tests::{catppuccin, write_family};

    fn path_entry(dir: &Path) -> Entry {
        Entry::Path {
            path: dir.display().to_string(),
        }
    }

    pub fn example_lock() -> Lock {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/example-plugin");
        let mut lock = Lock::default();
        lock.plugins
            .insert("example-terminal".into(), path_entry(&example));
        lock
    }

    fn plugin(dir: &Path, name: &str, index: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let manifest = format!("name = \"{name}\"\napi = 1\ndescription = \"x\"\npalette = true\n");
        std::fs::write(dir.join("plugin.toml"), manifest).unwrap();
        std::fs::write(dir.join("index.js"), index).unwrap();
    }

    #[test]
    fn applies_example_plugin_and_saves_state() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let lock = example_lock();
        let out_dir = tmp.path().join("terminal");
        let settings = Settings::parse(&format!(
            "plugins = [\"example-terminal\", \"nope\"]\n[example-terminal]\nconfig_dir = {:?}\n",
            out_dir.display().to_string()
        ))
        .unwrap();
        let theme = Store::new(&dirs, &lock)
            .resolve("catppuccin/latte")
            .unwrap();
        let wall = tmp.path().join("a.png");

        let found = targets(&dirs, &lock);
        assert_eq!(unknown_enabled(&settings, &found.targets).len(), 1);
        assert!(found.sources.last().unwrap().ends_with("example-plugin"));

        let out = apply(&dirs, &settings, &lock, &theme, Some(wall.clone())).unwrap();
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
    fn plugins_load_from_the_lock_only() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        plugin(&dirs.plugins().join("orphan"), "orphan", "");
        plugin(&dirs.plugins().join("mono/sub"), "mono", "");
        plugin(&tmp.path().join("local"), "renamed", "");
        let mut lock = Lock::default();
        lock.plugins.insert(
            "mono".into(),
            Entry::Git {
                url: "https://x/y".into(),
                subdir: Some("sub".into()),
                commit: "0123456789abcdef0123456789abcdef01234567".into(),
            },
        );
        lock.plugins
            .insert("local".into(), path_entry(&tmp.path().join("local")));
        lock.plugins
            .insert("gone".into(), path_entry(&tmp.path().join("gone")));
        let found = targets(&dirs, &lock);
        let names: Vec<_> = found.targets.iter().map(|t| t.name()).collect();
        assert!(names.contains(&"mono") && names.contains(&"local"));
        assert!(!names.contains(&"orphan") && !names.contains(&"gone"));
        assert_eq!(found.schemas.len(), 1);

        let out = target::run_all(
            &found.targets,
            &RunOptions {
                enabled: Some(&["local".to_string()]),
            },
            |_| Input {
                ctx: target::tests::test_ctx(None),
                palette_never: false,
                env: Env::default(),
            },
        );
        assert!(
            matches!(&out[0].1, Outcome::Failed { error } if error.contains("renamed") && error.contains("\"local\"")),
            "{out:?}"
        );
        assert_eq!(
            lock::status(&dirs, &lock).orphans,
            [dirs.plugins().join("orphan")]
        );
    }

    #[test]
    fn state_saved_on_partial_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let bad = tmp.path().join("bad");
        plugin(
            &bad,
            "bad",
            "export function apply() { throw new Error('boom'); }",
        );
        let mut lock = Lock::default();
        lock.plugins.insert("bad".into(), path_entry(&bad));
        let settings = Settings::parse("plugins = [\"bad\"]").unwrap();
        let theme = Store::new(&dirs, &lock)
            .resolve("catppuccin/mocha")
            .unwrap();
        let out = apply(&dirs, &settings, &lock, &theme, None).unwrap();
        assert!(matches!(&out[0].1, Outcome::Failed { error } if error == "boom"));
        let state = State::load(&dirs.state_file()).unwrap();
        assert_eq!(state.theme.as_deref(), Some("catppuccin/mocha"));
    }

    #[test]
    fn apply_keeps_the_schedule_slot() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let slot: jiff::Timestamp = "2026-11-29T18:00:00Z".parse().unwrap();
        State {
            theme: Some("catppuccin/latte".into()),
            wallpaper: None,
            slot_start: Some(slot),
        }
        .save(&dirs.state_file())
        .unwrap();
        let lock = Lock::default();
        let settings = Settings::parse("plugins = []").unwrap();
        let theme = Store::new(&dirs, &lock)
            .resolve("catppuccin/mocha")
            .unwrap();
        apply(&dirs, &settings, &lock, &theme, None).unwrap();
        let state = State::load(&dirs.state_file()).unwrap();
        assert_eq!(state.theme.as_deref(), Some("catppuccin/mocha"));
        assert_eq!(state.slot_start, Some(slot));
    }
}
