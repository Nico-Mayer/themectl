use std::path::Path;

use serde_json::{Map, Value, json};

use super::palette::{OPTIONAL, REQUIRED};
use crate::plugin::api::fs::write_atomic;

/// A plugin's optional schema files.
pub struct PluginSchemas {
    pub name: String,
    pub theme: Option<Value>,
    pub settings: Option<Value>,
}

impl PluginSchemas {
    pub fn read(name: &str, dir: &Path) -> Self {
        let load = |file: &str| {
            let text = std::fs::read_to_string(dir.join(file)).ok()?;
            match serde_json::from_str(&text) {
                Ok(v) => Some(v),
                Err(e) => {
                    tracing::warn!(plugin = name, "{file} is not valid JSON: {e}");
                    None
                }
            }
        };
        Self {
            name: name.to_string(),
            theme: load("theme.schema.json"),
            settings: load("settings.schema.json"),
        }
    }
}

fn palette() -> Value {
    let color = json!({ "type": "string", "pattern": "^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$" });
    let props: Map<String, Value> = REQUIRED
        .iter()
        .chain(OPTIONAL.iter())
        .map(|k| (k.to_string(), color.clone()))
        .collect();
    json!({ "type": "object", "properties": props, "additionalProperties": false })
}

fn spec(plugins: &[PluginSchemas]) -> Value {
    let mut props = Map::new();
    props.insert("appearance".into(), json!({ "enum": ["light", "dark"] }));
    props.insert(
        "wallpaper_sources".into(),
        json!({
            "description": "Theme ids (family/variant) or shared_wallpapers folder names",
            "type": "array", "items": { "type": "string" }, "uniqueItems": true
        }),
    );
    props.insert("palette".into(), palette());
    for p in plugins {
        let schema = p
            .theme
            .clone()
            .unwrap_or_else(|| json!({ "type": "object" }));
        props.insert(p.name.clone(), schema);
    }
    json!({ "type": "object", "properties": props })
}

pub fn theme_schema(plugins: &[PluginSchemas]) -> Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "themectl theme",
        "type": "object",
        "properties": {
            "defaults": spec(plugins),
            "variants": { "type": "object", "additionalProperties": spec(plugins) }
        },
        "additionalProperties": false
    })
}

pub fn settings_schema(plugins: &[PluginSchemas], builtins: &[&str]) -> Value {
    let mut props = Map::new();
    props.insert(
        "plugins".into(),
        json!({
            "description": "Plugins and builtins to run; all when unset",
            "type": "array", "items": { "type": "string" }, "uniqueItems": true
        }),
    );
    let slot = |appearance: &str| {
        json!({
            "description": format!("When and what to switch to for {appearance} themes"),
            "type": "object",
            "properties": {
                "at": { "description": "Local time as HH:MM", "type": "string", "pattern": "^([01][0-9]|2[0-3]):[0-5][0-9]$" },
                "theme": {
                    "description": format!("A theme id, \"random\" for any {appearance} theme, or a list of ids"),
                    "oneOf": [
                        { "type": "string", "pattern": "^(random|[^/]+/[^/]+)$" },
                        { "type": "array", "items": { "type": "string", "pattern": "^[^/]+/[^/]+$" }, "minItems": 1 }
                    ]
                }
            },
            "required": ["at", "theme"],
            "additionalProperties": false
        })
    };
    props.insert(
        "schedule".into(),
        json!({
            "description": "Switch between a light and a dark theme by time of day; run `themectl schedule install`",
            "type": "object",
            "properties": { "light": slot("light"), "dark": slot("dark") },
            "required": ["light", "dark"],
            "additionalProperties": false
        }),
    );
    let palette_switch = json!({ "enum": ["fallback", "never"], "description": "Build a theme from the palette when the theme has no section" });
    let table = |schema: Option<&Value>| {
        let mut s = schema
            .cloned()
            .unwrap_or_else(|| json!({ "type": "object" }));
        if let Some(obj) = s.as_object_mut() {
            let props = obj.entry("properties").or_insert_with(|| json!({}));
            props["palette"] = palette_switch.clone();
        }
        s
    };
    for name in builtins {
        props.insert(name.to_string(), table(None));
    }
    for p in plugins {
        props.insert(p.name.clone(), table(p.settings.as_ref()));
    }
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "themectl settings",
        "type": "object",
        "properties": props
    })
}

/// Writes the schemas and `themectl.d.ts` into `config` when they differ.
pub fn write_generated(
    config: &Path,
    plugins: &[PluginSchemas],
    builtins: &[&str],
) -> anyhow::Result<()> {
    let pretty = |v: Value| serde_json::to_string_pretty(&v).map(|s| s + "\n");
    let schemas = config.join("schemas");
    write_atomic(
        &schemas.join("theme.schema.json"),
        pretty(theme_schema(plugins))?.as_bytes(),
    )?;
    write_atomic(
        &schemas.join("settings.schema.json"),
        pretty(settings_schema(plugins, builtins))?.as_bytes(),
    )?;
    crate::plugin::write_types(config)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ghostty() -> PluginSchemas {
        PluginSchemas {
            name: "ghostty".into(),
            theme: Some(
                json!({ "type": "object", "properties": { "theme": { "type": "string" } } }),
            ),
            settings: Some(
                json!({ "type": "object", "properties": { "config": { "type": "string" } } }),
            ),
        }
    }

    #[test]
    fn theme_schema_snapshot() {
        let s = theme_schema(&[ghostty()]);
        assert_eq!(
            s["properties"]["defaults"]["properties"]["ghostty"]["properties"]["theme"]["type"],
            "string"
        );
        assert_eq!(
            s["properties"]["variants"]["additionalProperties"]["properties"]["ghostty"],
            s["properties"]["defaults"]["properties"]["ghostty"]
        );
        insta::assert_snapshot!(serde_json::to_string_pretty(&s).unwrap());
    }

    #[test]
    fn settings_schema_snapshot() {
        let s = settings_schema(&[ghostty()], &["wallpaper"]);
        assert_eq!(
            s["properties"]["ghostty"]["properties"]["palette"]["enum"][1],
            "never"
        );
        assert_eq!(
            s["properties"]["schedule"]["required"],
            json!(["light", "dark"])
        );
        insta::assert_snapshot!(serde_json::to_string_pretty(&s).unwrap());
    }

    /// Theme files point at this file on GitHub, so it must match the code.
    #[test]
    fn published_theme_schema_is_current() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/theme.schema.json");
        let want = serde_json::to_string_pretty(&theme_schema(&[])).unwrap()
            + "
";
        if std::env::var_os("THEMECTL_UPDATE_SCHEMA").is_some() {
            write_atomic(&path, want.as_bytes()).unwrap();
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            have == want,
            "schemas/theme.schema.json is out of date; run THEMECTL_UPDATE_SCHEMA=1 cargo test"
        );
    }

    #[test]
    fn written_once() {
        let dir = tempfile::tempdir().unwrap();
        write_generated(dir.path(), &[ghostty()], &["wallpaper"]).unwrap();
        let file = dir.path().join("schemas/theme.schema.json");
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_generated(dir.path(), &[ghostty()], &["wallpaper"]).unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().modified().unwrap(),
            before
        );
        assert!(dir.path().join("themectl.d.ts").exists());
    }
}
