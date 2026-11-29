use std::collections::BTreeMap;

use anyhow::{Context, bail};

use crate::plugin::api::color;

pub const REQUIRED: [&str; 19] = [
    "background",
    "foreground",
    "accent",
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

pub const OPTIONAL: [&str; 7] = [
    "surface",
    "border",
    "muted",
    "comment",
    "selection",
    "cursor",
    "accent_foreground",
];

pub type Palette = BTreeMap<String, String>;

/// Checks the merged palette of theme `id` and fills in derived colors.
/// Returns the full palette and warnings for unknown keys.
pub fn build(id: &str, raw: Option<&toml::Table>) -> anyhow::Result<(Palette, Vec<String>)> {
    let Some(raw) = raw else {
        bail!(
            "theme {id} has no [palette]; add the colors {}",
            REQUIRED.join(", ")
        );
    };
    let mut palette = Palette::new();
    let mut warnings = Vec::new();
    for (key, value) in raw {
        if !REQUIRED.contains(&key.as_str()) && !OPTIONAL.contains(&key.as_str()) {
            warnings.push(format!(
                "theme {id}: unknown palette color \"{key}\" is ignored"
            ));
            continue;
        }
        let Some(text) = value.as_str() else {
            bail!("theme {id}: palette color {key} must be a string like \"#1e1e2e\"");
        };
        color::Rgba::parse(text).with_context(|| format!("theme {id}: palette color {key}"))?;
        palette.insert(key.clone(), text.to_lowercase());
    }
    let missing: Vec<_> = REQUIRED
        .iter()
        .filter(|k| !palette.contains_key(**k))
        .collect();
    if !missing.is_empty() {
        let names: Vec<_> = missing.iter().map(|k| k.to_string()).collect();
        bail!("theme {id}: palette is missing {}", names.join(", "));
    }
    derive(&mut palette)?;
    Ok((palette, warnings))
}

fn derive(p: &mut Palette) -> anyhow::Result<()> {
    let get = |p: &Palette, k: &str| p[k].clone();
    let (bg, fg, accent) = (get(p, "background"), get(p, "foreground"), get(p, "accent"));
    let derived = [
        ("surface", color::mix(&bg, &fg, 0.08)?),
        ("border", color::mix(&bg, &fg, 0.15)?),
        ("muted", color::mix(&fg, &bg, 0.4)?),
        ("comment", get(p, "bright_black")),
        ("selection", color::mix(&bg, &accent, 0.25)?),
        ("cursor", fg.clone()),
        ("accent_foreground", best_contrast(&accent, &bg, &fg)?),
    ];
    for (key, value) in derived {
        p.entry(key.to_string()).or_insert(value);
    }
    Ok(())
}

fn best_contrast(on: &str, a: &str, b: &str) -> anyhow::Result<String> {
    let ratio = |x: &str| -> anyhow::Result<f64> {
        let (l1, l2) = (color::luminance(on)?, color::luminance(x)?);
        Ok((l1.max(l2) + 0.05) / (l1.min(l2) + 0.05))
    };
    Ok(if ratio(a)? >= ratio(b)? { a } else { b }.to_string())
}

/// Luminance midpoint used to tell light from dark backgrounds.
const MIDPOINT: f64 = 0.18;

/// A warning when the background does not fit the theme's appearance.
pub fn appearance_warning(id: &str, dark: bool, background: &str) -> Option<String> {
    let light_bg = color::luminance(background).ok()? > MIDPOINT;
    let appearance = if dark { "dark" } else { "light" };
    (light_bg == dark).then(|| {
        format!(
            "theme {id} is {appearance}, but its background {background} looks {}",
            if dark { "light" } else { "dark" }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> toml::Table {
        let mut t = toml::Table::new();
        for (i, key) in REQUIRED.iter().enumerate() {
            t.insert(
                key.to_string(),
                format!("#{:02x}{:02x}{:02x}", i * 10, i * 5, i * 3).into(),
            );
        }
        t.insert("background".into(), "#000000".into());
        t.insert("foreground".into(), "#FFFFFF".into());
        t.insert("accent".into(), "#ffcc00".into());
        t
    }

    #[test]
    fn derives_every_optional_color() {
        let (p, warnings) = build("a/b", Some(&full())).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(p["foreground"], "#ffffff");
        assert_eq!(p["surface"], "#141414");
        assert_eq!(p["border"], "#262626");
        assert_eq!(p["muted"], "#999999");
        assert_eq!(p["comment"], p["bright_black"]);
        assert_eq!(p["selection"], "#403300");
        assert_eq!(p["cursor"], "#ffffff");
        assert_eq!(p["accent_foreground"], "#000000");
        assert_eq!(p.len(), REQUIRED.len() + OPTIONAL.len());
    }

    #[test]
    fn own_values_kept() {
        let mut t = full();
        t.insert("surface".into(), "#111111".into());
        assert_eq!(build("a/b", Some(&t)).unwrap().0["surface"], "#111111");
    }

    #[test]
    fn missing_color_named() {
        let mut t = full();
        t.remove("bright_red");
        let err = build("a/b", Some(&t)).unwrap_err().to_string();
        assert!(err.contains("a/b") && err.contains("bright_red"), "{err}");
    }

    #[test]
    fn missing_palette_named() {
        let err = build("a/b", None).unwrap_err().to_string();
        assert!(err.contains("[palette]"), "{err}");
    }

    #[test]
    fn invalid_color_named() {
        let mut t = full();
        t.insert("accent".into(), "teal".into());
        let err = format!("{:#}", build("a/b", Some(&t)).unwrap_err());
        assert!(err.contains("accent") && err.contains("teal"), "{err}");
    }

    #[test]
    fn unknown_key_warns() {
        let mut t = full();
        t.insert("bright_whte".into(), "#ffffff".into());
        let (p, warnings) = build("a/b", Some(&t)).unwrap();
        assert!(!p.contains_key("bright_whte"));
        assert!(warnings[0].contains("bright_whte") && warnings[0].contains("a/b"));
    }

    #[test]
    fn appearance_mismatch() {
        assert!(
            appearance_warning("a/b", true, "#ffffff")
                .unwrap()
                .contains("#ffffff")
        );
        assert!(appearance_warning("a/b", true, "#1e1e2e").is_none());
        assert!(appearance_warning("a/b", false, "#eff1f5").is_none());
        assert!(appearance_warning("a/b", false, "#808080").is_none());
        assert!(appearance_warning("a/b", false, "#303030").is_some());
    }
}
