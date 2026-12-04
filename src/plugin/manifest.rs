use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const SUPPORTED_API: u32 = 1;

pub const RESERVED_NAMES: &[&str] = &[
    "system-appearance",
    "wallpaper",
    "appearance",
    "palette",
    "plugins",
    "schedule",
    "defaults",
    "variants",
];

const KNOWN_KEYS: &[&str] = &[
    "name",
    "api",
    "description",
    "version",
    "platforms",
    "palette",
];

pub const SCHEMA_FILES: &[&str] = &["theme.schema.json", "settings.schema.json"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Macos,
    Linux,
    Windows,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Macos, Platform::Linux, Platform::Windows];

    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Macos
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Platform::Macos => "macos",
            Platform::Linux => "linux",
            Platform::Windows => "windows",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manifest {
    pub name: String,
    pub api: u32,
    pub description: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default = "all_platforms")]
    pub platforms: Vec<Platform>,
    #[serde(default)]
    pub palette: bool,
}

fn all_platforms() -> Vec<Platform> {
    Platform::ALL.to_vec()
}

/// Runtime parsing: unknown keys are ignored so newer plugins load on older cores.
pub fn parse(text: &str) -> Result<Manifest, Vec<String>> {
    let manifest: Manifest = toml::from_str(text).map_err(|e| vec![toml_error(&e)])?;
    let problems = validate(&manifest);
    if problems.is_empty() {
        Ok(manifest)
    } else {
        Err(problems)
    }
}

/// `plugin check` parsing: like [`parse`], but unknown keys are problems too.
pub fn parse_strict(text: &str) -> Result<Manifest, Vec<String>> {
    let mut problems = Vec::new();
    if let Ok(table) = text.parse::<toml::Table>() {
        for key in table.keys().filter(|k| !KNOWN_KEYS.contains(&k.as_str())) {
            problems.push(format!("plugin.toml has an unknown key \"{key}\""));
        }
    }
    match parse(text) {
        Ok(manifest) if problems.is_empty() => Ok(manifest),
        Ok(_) => Err(problems),
        Err(mut errs) => {
            errs.append(&mut problems);
            Err(errs)
        }
    }
}

pub fn read(dir: &Path) -> anyhow::Result<Manifest> {
    let path = dir.join("plugin.toml");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| anyhow::anyhow!("cannot read {}: {e}", path.display()))?;
    parse(&text).map_err(|problems| anyhow::anyhow!(problems.join("; ")))
}

fn validate(m: &Manifest) -> Vec<String> {
    let mut problems = Vec::new();
    if !valid_name(&m.name) {
        problems.push(format!(
            "name \"{}\" is not allowed: use lowercase letters, digits and dashes, starting with a letter or digit (^[a-z0-9][a-z0-9-]*$)",
            m.name
        ));
    } else if RESERVED_NAMES.contains(&m.name.as_str()) {
        problems.push(format!("name \"{}\" is reserved by themectl", m.name));
    }
    if m.api != SUPPORTED_API {
        problems.push(format!(
            "plugin \"{}\" needs plugin API {}, but this themectl supports API {SUPPORTED_API}; update themectl or the plugin",
            m.name, m.api
        ));
    }
    if m.description.trim().is_empty() {
        problems.push("description is empty".into());
    }
    problems
}

pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn toml_error(e: &toml::de::Error) -> String {
    format!("plugin.toml: {}", e.message())
}

/// Checks files around the manifest: `index.js` exists and schema files are JSON.
pub fn check_layout(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for file in ["plugin.toml", "index.js"] {
        if !dir.join(file).is_file() {
            problems.push(format!("{file} is missing"));
        }
    }
    for file in SCHEMA_FILES {
        let path = dir.join(file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Err(e) = serde_json::from_str::<serde_json::Value>(&text) {
            problems.push(format!("{file} is not valid JSON: {e}"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = "name = \"ghostty\"\napi = 1\ndescription = \"Ghostty terminal\"\n";

    #[test]
    fn minimal_manifest_defaults() {
        let m = parse(MINIMAL).unwrap();
        assert_eq!(m.name, "ghostty");
        assert_eq!(m.platforms, Platform::ALL.to_vec());
        assert!(!m.palette);
        assert_eq!(m.version, None);
    }

    #[test]
    fn missing_description_is_named() {
        let err = parse("name = \"x\"\napi = 1\n").unwrap_err();
        assert!(err[0].contains("description"), "{err:?}");
    }

    #[test]
    fn unknown_platform_is_named() {
        let err = parse(&format!("{MINIMAL}platforms = [\"beos\"]\n")).unwrap_err();
        assert!(err[0].contains("beos"), "{err:?}");
    }

    #[test]
    fn invalid_name_states_pattern() {
        let err = parse(&MINIMAL.replace("ghostty", "Ghostty_Theme")).unwrap_err();
        assert!(err[0].contains("^[a-z0-9][a-z0-9-]*$"), "{err:?}");
    }

    #[test]
    fn reserved_name() {
        for name in ["palette", "defaults", "variants"] {
            let err = parse(&MINIMAL.replace("ghostty", name)).unwrap_err();
            assert!(err[0].contains("reserved"), "{name}: {err:?}");
        }
    }

    #[test]
    fn unsupported_api_names_versions() {
        let err = parse(&MINIMAL.replace("api = 1", "api = 2")).unwrap_err();
        assert!(err[0].contains("ghostty") && err[0].contains("API 2") && err[0].contains("API 1"));
        assert!(err[0].contains("update themectl"));
    }

    #[test]
    fn unknown_key_ignored_at_runtime_but_not_in_check() {
        let text = format!("{MINIMAL}future = true\n");
        assert!(parse(&text).is_ok());
        let err = parse_strict(&text).unwrap_err();
        assert!(err[0].contains("future"), "{err:?}");
    }

    #[test]
    fn several_problems_are_all_reported() {
        let text = "name = \"Bad\"\napi = 2\ndescription = \"x\"\nextra = 1\n";
        assert_eq!(parse_strict(text).unwrap_err().len(), 3);
    }

    #[test]
    fn layout_missing_index_js() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("plugin.toml"), MINIMAL).unwrap();
        assert_eq!(check_layout(dir.path()), vec!["index.js is missing"]);
    }

    #[test]
    fn layout_invalid_schema_json() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("plugin.toml"), MINIMAL).unwrap();
        std::fs::write(dir.path().join("index.js"), "").unwrap();
        std::fs::write(dir.path().join("theme.schema.json"), "{ nope").unwrap();
        let problems = check_layout(dir.path());
        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("theme.schema.json is not valid JSON"));
    }
}
