use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, bail};
use serde_json::{Map, Value};

use super::schedule::Schedule;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteMode {
    #[default]
    Fallback,
    Never,
}

/// `themectl.toml`: the enable list, the schedule and one table per plugin
/// or builtin.
#[derive(Debug, Default)]
pub struct Settings {
    pub plugins: Option<Vec<String>>,
    pub schedule: Option<Schedule>,
    tables: BTreeMap<String, Map<String, Value>>,
    palette: BTreeMap<String, PaletteMode>,
}

impl Settings {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).with_context(|| format!("invalid {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
        }
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let table: toml::Table = text.parse()?;
        let mut settings = Self::default();
        for (key, value) in table {
            match (key.as_str(), value) {
                ("plugins", toml::Value::Array(items)) => {
                    let names = items
                        .into_iter()
                        .map(|v| match v {
                            toml::Value::String(s) => Ok(s),
                            other => bail!("plugins must list names, found {other}"),
                        })
                        .collect::<anyhow::Result<_>>()?;
                    settings.plugins = Some(names);
                }
                ("plugins", _) => bail!("plugins must be a list of names"),
                ("schedule", toml::Value::Table(t)) => {
                    settings.schedule = Some(Schedule::parse(t)?)
                }
                ("schedule", _) => bail!("schedule must be a table: [schedule]"),
                (name, toml::Value::Table(t)) => {
                    let mut map: Map<String, Value> = serde_json::to_value(t)?
                        .as_object()
                        .cloned()
                        .unwrap_or_default();
                    if let Some(mode) = map.remove("palette") {
                        let mode = match mode.as_str() {
                            Some("fallback") => PaletteMode::Fallback,
                            Some("never") => PaletteMode::Never,
                            _ => bail!(
                                "[{name}] palette must be \"fallback\" or \"never\", found {mode}"
                            ),
                        };
                        settings.palette.insert(name.to_string(), mode);
                    }
                    settings.tables.insert(name.to_string(), map);
                }
                (name, _) => bail!("unknown setting \"{name}\""),
            }
        }
        Ok(settings)
    }

    /// The target's settings without the core's `palette` key.
    pub fn table(&self, name: &str) -> Map<String, Value> {
        self.tables.get(name).cloned().unwrap_or_default()
    }

    pub fn palette_mode(&self, name: &str) -> PaletteMode {
        self.palette.get(name).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&dir.path().join("themectl.toml")).unwrap();
        assert!(s.plugins.is_none());
        assert!(s.table("ghostty").is_empty());
    }

    #[test]
    fn enable_list_and_tables() {
        let s = Settings::parse(
            "plugins = [\"ghostty\"]\n[ghostty]\nconfig = \"~/x\"\npalette = \"never\"\n",
        )
        .unwrap();
        assert_eq!(s.plugins.as_deref(), Some(&["ghostty".to_string()][..]));
        assert_eq!(s.table("ghostty").get("config").unwrap(), "~/x");
        assert!(!s.table("ghostty").contains_key("palette"));
        assert_eq!(s.palette_mode("ghostty"), PaletteMode::Never);
        assert_eq!(s.palette_mode("nvim"), PaletteMode::Fallback);
    }

    #[test]
    fn schedule_is_not_a_plugin_table() {
        let s = Settings::parse(
            "[schedule]
light = { at = \"07:00\", theme = \"random\" }
dark = { at = \"19:00\", theme = \"random\" }
",
        )
        .unwrap();
        assert!(s.schedule.is_some());
        assert!(s.table("schedule").is_empty());
    }

    #[test]
    fn invalid_schedule_names_file_and_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themectl.toml");
        std::fs::write(
            &path,
            "[schedule.light]
at = \"7am\"
",
        )
        .unwrap();
        let msg = format!("{:#}", Settings::load(&path).unwrap_err());
        assert!(
            msg.contains("themectl.toml") && msg.contains("schedule.light.at"),
            "{msg}"
        );
    }

    #[test]
    fn invalid_palette_switch_is_named() {
        let err = Settings::parse("[ghostty]\npalette = \"sometimes\"\n").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("[ghostty]") && msg.contains("\"never\""),
            "{msg}"
        );
    }

    #[test]
    fn file_path_in_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("themectl.toml");
        std::fs::write(&path, "plugins = 1").unwrap();
        let msg = format!("{:#}", Settings::load(&path).unwrap_err());
        assert!(msg.contains("themectl.toml"), "{msg}");
    }
}
