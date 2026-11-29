use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::Serialize;

use super::dirs::Dirs;
use super::lock::Lock;
use super::palette::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

impl fmt::Display for Appearance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        })
    }
}

/// A resolved `family/variant`.
#[derive(Debug, Clone, Serialize)]
pub struct Theme {
    pub id: String,
    pub family: String,
    pub variant: String,
    pub appearance: Appearance,
    pub wallpaper_sources: Vec<String>,
    pub palette: Palette,
    pub sections: BTreeMap<String, serde_json::Value>,
    #[serde(skip)]
    pub family_dir: PathBuf,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

impl Theme {
    pub fn variant_dir(&self) -> PathBuf {
        self.family_dir.join(&self.variant)
    }
}

pub struct Family {
    pub name: String,
    pub dir: PathBuf,
}

pub struct Store {
    own: PathBuf,
    cloned: PathBuf,
    /// Cloned families with a `[themes.<name>]` lock entry.
    locked: Vec<String>,
}

impl Store {
    pub fn new(dirs: &Dirs, lock: &Lock) -> Self {
        Self {
            own: dirs.own_themes(),
            cloned: dirs.cloned_themes(),
            locked: lock.themes.keys().cloned().collect(),
        }
    }

    fn own_families(&self) -> Vec<(String, PathBuf)> {
        family_dirs(&self.own)
    }

    fn cloned_families(&self) -> Vec<(String, PathBuf)> {
        family_dirs(&self.cloned)
            .into_iter()
            .filter(|(name, _)| self.locked.contains(name))
            .collect()
    }

    /// The folder of family `name`; the own theme folder wins.
    pub fn family_dir(&self, name: &str) -> Option<PathBuf> {
        self.families()
            .into_iter()
            .find(|f| f.name == name)
            .map(|f| f.dir)
    }

    /// Families from both theme folders; the own folder wins on a clash.
    pub fn families(&self) -> Vec<Family> {
        let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
        for (name, dir) in self
            .own_families()
            .into_iter()
            .chain(self.cloned_families())
        {
            found.entry(name).or_insert(dir);
        }
        found
            .into_iter()
            .map(|(name, dir)| Family { name, dir })
            .collect()
    }

    /// Family names present in both theme folders.
    pub fn duplicates(&self) -> Vec<String> {
        let cloned: Vec<String> = self.cloned_families().into_iter().map(|(n, _)| n).collect();
        self.own_families()
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| cloned.contains(n))
            .collect()
    }

    /// Folders that look like families but break the name rule.
    pub fn invalid_names(&self) -> Vec<PathBuf> {
        read_dir_names(&self.own)
            .into_iter()
            .filter(|(name, dir)| dir.join("theme.toml").is_file() && !valid_name(name))
            .map(|(_, dir)| dir)
            .collect()
    }

    pub fn resolve(&self, id: &str) -> anyhow::Result<Theme> {
        let Some((family, variant)) = id.split_once('/') else {
            bail!(
                "theme id \"{id}\" must look like family/variant; run `themectl list` to see themes"
            );
        };
        let Some(fam) = self.families().into_iter().find(|f| f.name == family) else {
            bail!("theme family \"{family}\" not found; run `themectl list` to see themes");
        };
        let file = read_family(&fam.dir)?;
        let Some(spec) = file.variants.get(variant) else {
            bail!(
                "theme {id} not found: {family} has no variant \"{variant}\"; run `themectl list` to see themes"
            );
        };
        resolve(&fam, variant, &file.defaults, spec)
    }

    /// Every resolvable theme, sorted by id, plus warnings for the rest.
    pub fn list(&self, filter: Option<Appearance>) -> (Vec<Theme>, Vec<String>) {
        let mut themes = Vec::new();
        let mut warnings: Vec<String> = self
            .invalid_names()
            .iter()
            .map(|dir| format!("{} is skipped: family names use lowercase letters, digits, dots, underscores and dashes", dir.display()))
            .collect();
        for fam in self.families() {
            let file = match read_family(&fam.dir) {
                Ok(f) => f,
                Err(e) => {
                    warnings.push(format!("{e:#}"));
                    continue;
                }
            };
            for (variant, spec) in &file.variants {
                match resolve(&fam, variant, &file.defaults, spec) {
                    Ok(t) if filter.is_none_or(|a| a == t.appearance) => themes.push(t),
                    Ok(_) => {}
                    Err(e) => warnings.push(format!("{e:#}")),
                }
            }
        }
        themes.sort_by(|a, b| a.id.cmp(&b.id));
        (themes, warnings)
    }

    /// A random theme with the given appearance, other than `current` when
    /// another one matches.
    pub fn random(
        &self,
        filter: Option<Appearance>,
        current: Option<&str>,
    ) -> anyhow::Result<Theme> {
        let (mut themes, _) = self.list(filter);
        if themes.len() > 1 {
            themes.retain(|t| Some(t.id.as_str()) != current);
        }
        if themes.is_empty() {
            let kind = filter.map(|a| format!("{a} ")).unwrap_or_default();
            bail!("no {kind}themes found; run `themectl list` to see themes");
        }
        Ok(themes.swap_remove(fastrand::usize(..themes.len())))
    }
}

/// Variant ids of the family in `dir` that resolve; an error when none does.
pub fn resolvable_variants(name: &str, dir: &Path) -> anyhow::Result<Vec<String>> {
    let file = read_family(dir)?;
    let fam = Family {
        name: name.to_string(),
        dir: dir.to_path_buf(),
    };
    let mut ok = Vec::new();
    let mut first_error = None;
    for (variant, spec) in &file.variants {
        match resolve(&fam, variant, &file.defaults, spec) {
            Ok(t) => ok.push(t.id),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    match (ok.is_empty(), first_error) {
        (true, Some(e)) => Err(e.context(format!("theme {name} has no usable variant"))),
        (true, None) => bail!("theme {name} has no variants"),
        _ => Ok(ok),
    }
}

/// Family and variant names; they become folder names, so no `/` or `..`.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

fn read_dir_names(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect()
}

fn family_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    read_dir_names(root)
        .into_iter()
        .filter(|(name, dir)| valid_name(name) && dir.join("theme.toml").is_file())
        .collect()
}

struct ThemeFile {
    defaults: toml::Table,
    variants: BTreeMap<String, toml::Table>,
}

fn read_family(dir: &Path) -> anyhow::Result<ThemeFile> {
    let path = dir.join("theme.toml");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let mut table: toml::Table = text
        .parse()
        .with_context(|| format!("invalid {}", path.display()))?;
    let table_of = |v: toml::Value, what: &str| match v {
        toml::Value::Table(t) => Ok(t),
        _ => bail!("{}: {what} must be a table", path.display()),
    };
    let defaults = match table.remove("defaults") {
        Some(v) => table_of(v, "[defaults]")?,
        None => toml::Table::new(),
    };
    let mut variants = BTreeMap::new();
    if let Some(v) = table.remove("variants") {
        for (name, spec) in table_of(v, "[variants]")? {
            if !valid_name(&name) {
                bail!(
                    "{}: variant name \"{name}\" is not allowed; use lowercase letters, digits, dots, underscores and dashes",
                    path.display()
                );
            }
            variants.insert(name.clone(), table_of(spec, &format!("[variants.{name}]"))?);
        }
    }
    Ok(ThemeFile { defaults, variants })
}

/// Per top-level key the variant wins; tables merge one level deep, with
/// arrays and nested tables replaced whole.
fn merge(defaults: &toml::Table, variant: &toml::Table) -> toml::Table {
    let mut out = defaults.clone();
    for (key, value) in variant {
        match (out.get_mut(key), value) {
            (Some(toml::Value::Table(base)), toml::Value::Table(over)) => {
                for (k, v) in over {
                    base.insert(k.clone(), v.clone());
                }
            }
            _ => {
                out.insert(key.clone(), value.clone());
            }
        }
    }
    out
}

fn resolve(
    fam: &Family,
    variant: &str,
    defaults: &toml::Table,
    spec: &toml::Table,
) -> anyhow::Result<Theme> {
    let id = format!("{}/{variant}", fam.name);
    let mut merged = merge(defaults, spec);

    let appearance = match merged.remove("appearance") {
        Some(toml::Value::String(s)) if s == "light" => Appearance::Light,
        Some(toml::Value::String(s)) if s == "dark" => Appearance::Dark,
        Some(other) => bail!("theme {id}: appearance must be \"light\" or \"dark\", found {other}"),
        None => bail!("theme {id}: appearance is not set in the variant or in [defaults]"),
    };

    let wallpaper_sources = match merged.remove("wallpaper_sources") {
        None => Vec::new(),
        Some(toml::Value::Array(items)) => items
            .into_iter()
            .map(|v| v.as_str().map(str::to_string))
            .collect::<Option<_>>()
            .with_context(|| format!("theme {id}: wallpaper_sources must be a list of strings"))?,
        Some(_) => bail!("theme {id}: wallpaper_sources must be a list of strings"),
    };

    let raw_palette = match merged.remove("palette") {
        Some(toml::Value::Table(t)) => Some(t),
        Some(_) => bail!("theme {id}: palette must be a table"),
        None => None,
    };
    let (palette, mut warnings) = palette::build(&id, raw_palette.as_ref())?;
    if let Some(w) =
        palette::appearance_warning(&id, appearance == Appearance::Dark, &palette["background"])
    {
        warnings.push(w);
    }

    let mut sections = BTreeMap::new();
    for (key, value) in merged {
        match value {
            toml::Value::Table(t) => {
                sections.insert(key, serde_json::to_value(t)?);
            }
            _ => warnings.push(format!(
                "theme {id}: \"{key}\" is not a known setting and is ignored"
            )),
        }
    }

    Ok(Theme {
        id,
        family: fam.name.clone(),
        variant: variant.to_string(),
        appearance,
        wallpaper_sources,
        palette,
        sections,
        family_dir: fam.dir.clone(),
        warnings,
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const PALETTE: &str = "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#cba6f7\"\nblack = \"#45475a\"\nred = \"#f38ba8\"\ngreen = \"#a6e3a1\"\nyellow = \"#f9e2af\"\nblue = \"#89b4fa\"\nmagenta = \"#f5c2e7\"\ncyan = \"#94e2d5\"\nwhite = \"#bac2de\"\nbright_black = \"#585b70\"\nbright_red = \"#f38ba8\"\nbright_green = \"#a6e3a1\"\nbright_yellow = \"#f9e2af\"\nbright_blue = \"#89b4fa\"\nbright_magenta = \"#f5c2e7\"\nbright_cyan = \"#94e2d5\"\nbright_white = \"#a6adc8\"\n";

    pub fn write_family(root: &Path, name: &str, body: &str) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("theme.toml"), body).unwrap();
        dir
    }

    pub fn catppuccin() -> String {
        format!(
            "[defaults]\nappearance = \"dark\"\nwallpaper_sources = [\"nature\"]\n\n[defaults.palette]\n{PALETTE}\n[defaults.zed]\ntheme = \"Mocha\"\nicon_theme = \"Mocha Icons\"\n\n[variants.mocha]\n\n[variants.latte]\nappearance = \"light\"\nwallpaper_sources = [\"city\"]\n\n[variants.latte.palette]\nbackground = \"#eff1f5\"\nforeground = \"#4c4f69\"\n\n[variants.latte.zed]\ntheme = \"Latte\"\n"
        )
    }

    fn setup() -> (tempfile::TempDir, Dirs, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let store = Store::new(&dirs, &Lock::default());
        (tmp, dirs, store)
    }

    #[test]
    fn resolved_theme_snapshot() {
        let (_tmp, _, store) = setup();
        let latte = store.resolve("catppuccin/latte").unwrap();
        insta::assert_snapshot!(serde_json::to_string_pretty(&latte).unwrap());
    }

    #[test]
    fn empty_variant_inherits() {
        let (_tmp, _, store) = setup();
        let mocha = store.resolve("catppuccin/mocha").unwrap();
        assert_eq!(mocha.appearance, Appearance::Dark);
        assert_eq!(mocha.sections["zed"]["theme"], "Mocha");
        assert_eq!(mocha.wallpaper_sources, ["nature"]);
    }

    #[test]
    fn section_and_palette_merge_per_key() {
        let (_tmp, _, store) = setup();
        let latte = store.resolve("catppuccin/latte").unwrap();
        assert_eq!(latte.sections["zed"]["theme"], "Latte");
        assert_eq!(latte.sections["zed"]["icon_theme"], "Mocha Icons");
        assert_eq!(latte.palette["background"], "#eff1f5");
        assert_eq!(latte.palette["red"], "#f38ba8");
        assert_eq!(latte.wallpaper_sources, ["city"]);
        assert!(latte.warnings.is_empty(), "{:?}", latte.warnings);
    }

    #[test]
    fn missing_appearance() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_family(
            &dirs.own_themes(),
            "x",
            &format!("[defaults.palette]\n{PALETTE}\n[variants.a]\n"),
        );
        let err = Store::new(&dirs, &Lock::default())
            .resolve("x/a")
            .unwrap_err()
            .to_string();
        assert!(err.contains("x/a") && err.contains("appearance"), "{err}");
    }

    #[test]
    fn own_family_wins_and_duplicates_reported() {
        let (_tmp, dirs, _) = setup();
        let body = catppuccin().replace("\"Latte\"", "\"Cloned\"");
        write_family(&dirs.cloned_themes(), "catppuccin", &body);
        write_family(&dirs.cloned_themes(), "nord", &body);
        write_family(&dirs.cloned_themes(), "unlocked", &body);
        let store = Store::new(&dirs, &locked(&["catppuccin", "nord"]));
        assert_eq!(
            store.resolve("catppuccin/latte").unwrap().sections["zed"]["theme"],
            "Latte"
        );
        assert_eq!(
            store.resolve("nord/latte").unwrap().sections["zed"]["theme"],
            "Cloned"
        );
        assert_eq!(store.duplicates(), ["catppuccin"]);
        assert!(store.resolve("unlocked/latte").is_err());
        assert!(store.family_dir("unlocked").is_none());
    }

    pub fn locked(names: &[&str]) -> Lock {
        let mut lock = Lock::default();
        for name in names {
            lock.themes.insert(
                name.to_string(),
                crate::core::lock::Entry::Git {
                    url: "https://example.com/x".into(),
                    subdir: None,
                    commit: "0123456789abcdef0123456789abcdef01234567".into(),
                },
            );
        }
        lock
    }

    #[test]
    fn folders_without_theme_toml_or_bad_names_skipped() {
        let (_tmp, dirs, store) = setup();
        std::fs::create_dir_all(dirs.own_themes().join("notes")).unwrap();
        write_family(&dirs.own_themes(), "Bad Name", &catppuccin());
        let names: Vec<_> = store.families().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["catppuccin"]);
        let (_, warnings) = store.list(None);
        assert!(
            warnings.iter().any(|w| w.contains("Bad Name")),
            "{warnings:?}"
        );
    }

    #[test]
    fn list_sorted_filtered_and_warns_broken() {
        let (_tmp, dirs, store) = setup();
        write_family(&dirs.own_themes(), "broken", "[variants.a]\n");
        write_family(&dirs.own_themes(), "invalid", "not toml [");
        let (all, warnings) = store.list(None);
        let ids: Vec<_> = all.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["catppuccin/latte", "catppuccin/mocha"]);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        let (light, _) = store.list(Some(Appearance::Light));
        assert_eq!(light.len(), 1);
        assert_eq!(light[0].id, "catppuccin/latte");
    }

    #[test]
    fn random_avoids_current() {
        let (_tmp, _, store) = setup();
        for _ in 0..20 {
            let t = store.random(None, Some("catppuccin/mocha")).unwrap();
            assert_eq!(t.id, "catppuccin/latte");
        }
        assert_eq!(
            store
                .random(Some(Appearance::Dark), Some("catppuccin/mocha"))
                .unwrap()
                .id,
            "catppuccin/mocha"
        );
    }

    #[test]
    fn random_nothing_matches() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(&Dirs::under(tmp.path()), &Lock::default());
        let err = store
            .random(Some(Appearance::Light), None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("themectl list"), "{err}");
    }

    #[test]
    fn variant_names_cannot_leave_the_family() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let body = catppuccin().replace("[variants.mocha]", "[variants.\"../../x\"]");
        write_family(&dirs.own_themes(), "evil", &body);
        let err = format!(
            "{:#}",
            Store::new(&dirs, &Lock::default())
                .resolve("evil/latte")
                .unwrap_err()
        );
        assert!(err.contains("../../x"), "{err}");
    }

    #[test]
    fn unknown_ids() {
        let (_tmp, _, store) = setup();
        for id in ["nope/x", "catppuccin/frappe", "catppuccin"] {
            let err = store.resolve(id).unwrap_err().to_string();
            assert!(err.contains("themectl list"), "{err}");
        }
    }
}
