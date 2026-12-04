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

/// A resolved `name` or `name:variant`.
#[derive(Debug, Clone, Serialize)]
pub struct Theme {
    pub id: String,
    pub appearance: Appearance,
    pub palette: Palette,
    pub sections: BTreeMap<String, serde_json::Value>,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub variant_dir: Option<PathBuf>,
    #[serde(skip)]
    pub warnings: Vec<String>,
}

impl Theme {
    /// The variant folder, if any, then the theme folder.
    pub fn dirs(&self) -> Vec<PathBuf> {
        self.variant_dir
            .iter()
            .chain([&self.dir])
            .cloned()
            .collect()
    }
}

pub struct ThemeFolder {
    pub name: String,
    pub dir: PathBuf,
}

pub struct Store {
    own: PathBuf,
    cloned: PathBuf,
    /// Cloned themes with a `[themes.<name>]` lock entry.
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

    fn own_folders(&self) -> Vec<(String, PathBuf)> {
        theme_dirs(&self.own)
    }

    fn cloned_folders(&self) -> Vec<(String, PathBuf)> {
        theme_dirs(&self.cloned)
            .into_iter()
            .filter(|(name, _)| self.locked.contains(name))
            .collect()
    }

    /// Theme folders from both places; the own folder wins on a clash.
    pub fn folders(&self) -> Vec<ThemeFolder> {
        let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
        for (name, dir) in self.own_folders().into_iter().chain(self.cloned_folders()) {
            found.entry(name).or_insert(dir);
        }
        found
            .into_iter()
            .map(|(name, dir)| ThemeFolder { name, dir })
            .collect()
    }

    /// Theme names present in both theme folders.
    pub fn duplicates(&self) -> Vec<String> {
        let cloned: Vec<String> = self.cloned_folders().into_iter().map(|(n, _)| n).collect();
        self.own_folders()
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| cloned.contains(n))
            .collect()
    }

    /// Why each own folder with a `theme.toml` is skipped.
    fn skipped_folders(&self) -> Vec<String> {
        read_dir_names(&self.own)
            .into_iter()
            .filter(|(name, dir)| dir.join("theme.toml").is_file() && !theme_name_allowed(name))
            .map(|(name, dir)| {
                if name == RESERVED_THEME_NAME {
                    format!("{} is skipped: `random` is not allowed as a theme name", dir.display())
                } else {
                    format!("{} is skipped: theme names use lowercase letters, digits, dots, underscores and dashes", dir.display())
                }
            })
            .collect()
    }

    pub fn resolve(&self, id: &str) -> anyhow::Result<Theme> {
        let Some((name, variant)) = parse_id(id) else {
            bail!(
                "theme id \"{id}\" must look like name or name:variant; run `themectl list` to see themes"
            );
        };
        let Some(folder) = self.folders().into_iter().find(|f| f.name == name) else {
            bail!(
                "theme {id} not found: no theme named \"{name}\"; run `themectl list` to see themes"
            );
        };
        let file = read_theme(&folder.dir)?;
        match (variant, file.variants) {
            (None, None) => resolve(&folder, None, file.base),
            (Some(v), Some(variants)) => match variants.get(v) {
                Some(spec) => resolve(&folder, Some(v), merge(&file.base, spec)),
                None => bail!(
                    "theme {id} not found: {name} has no variant \"{v}\"; run `themectl list` to see themes"
                ),
            },
            (None, Some(variants)) if variants.is_empty() => {
                bail!(empty_variants(name))
            }
            (None, Some(variants)) => {
                let ids: Vec<String> = variants.keys().map(|v| format!("{name}:{v}")).collect();
                bail!(
                    "theme {name} has variants; choose one of {}",
                    ids.join(", ")
                )
            }
            (Some(_), None) => bail!("theme {name} has no variants; use `{name}`"),
        }
    }

    /// Every resolvable theme, sorted by id, plus warnings for the rest.
    pub fn list(&self, filter: Option<Appearance>) -> (Vec<Theme>, Vec<String>) {
        let mut themes = Vec::new();
        let mut warnings = self.skipped_folders();
        for folder in self.folders() {
            let file = match read_theme(&folder.dir) {
                Ok(f) => f,
                Err(e) => {
                    warnings.push(format!("{e:#}"));
                    continue;
                }
            };
            for result in resolve_all(&folder, file) {
                match result {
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

/// Ids of the themes in `dir` that resolve; an error when none does.
pub fn resolvable_ids(name: &str, dir: &Path) -> anyhow::Result<Vec<String>> {
    let folder = ThemeFolder {
        name: name.to_string(),
        dir: dir.to_path_buf(),
    };
    let mut ok = Vec::new();
    let mut first_error = None;
    for result in resolve_all(&folder, read_theme(dir)?) {
        match result {
            Ok(t) => ok.push(t.id),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    match first_error {
        Some(e) if ok.is_empty() => Err(e.context(format!("no theme in {name} resolves"))),
        _ => Ok(ok),
    }
}

const RESERVED_THEME_NAME: &str = "random";

/// Theme and variant names; they become folder names, so no `/` or `..`,
/// and no `:`, which separates them in ids.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
}

/// A valid name that does not clash with `set random`.
pub fn theme_name_allowed(name: &str) -> bool {
    valid_name(name) && name != RESERVED_THEME_NAME
}

/// Splits `name` or `name:variant`; `None` for any other shape.
pub fn parse_id(id: &str) -> Option<(&str, Option<&str>)> {
    match id.split_once(':') {
        None => valid_name(id).then_some((id, None)),
        Some((name, variant)) => {
            (valid_name(name) && valid_name(variant)).then_some((name, Some(variant)))
        }
    }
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

fn theme_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    read_dir_names(root)
        .into_iter()
        .filter(|(name, dir)| theme_name_allowed(name) && dir.join("theme.toml").is_file())
        .collect()
}

struct ThemeFile {
    base: toml::Table,
    /// `None` without a `[variants]` table: the file is one theme.
    variants: Option<BTreeMap<String, toml::Table>>,
}

fn read_theme(dir: &Path) -> anyhow::Result<ThemeFile> {
    let path = dir.join("theme.toml");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let mut base: toml::Table = text
        .parse()
        .with_context(|| format!("invalid {}", path.display()))?;
    if base.contains_key("defaults") {
        bail!(
            "{}: [defaults] is no longer used; move the keys of [defaults] to the top level",
            path.display()
        );
    }
    let variants = match base.remove("variants") {
        None => None,
        Some(toml::Value::Table(table)) => {
            let mut variants = BTreeMap::new();
            for (name, spec) in table {
                if !valid_name(&name) {
                    bail!(
                        "{}: variant name \"{name}\" is not allowed; use lowercase letters, digits, dots, underscores and dashes",
                        path.display()
                    );
                }
                let toml::Value::Table(spec) = spec else {
                    bail!("{}: [variants.{name}] must be a table", path.display());
                };
                variants.insert(name, spec);
            }
            Some(variants)
        }
        Some(_) => bail!("{}: [variants] must be a table", path.display()),
    };
    Ok(ThemeFile { base, variants })
}

fn empty_variants(name: &str) -> String {
    format!("theme {name} has an empty [variants] table and no themes")
}

/// Every theme the file declares, in variant order.
fn resolve_all(folder: &ThemeFolder, file: ThemeFile) -> Vec<anyhow::Result<Theme>> {
    match file.variants {
        None => vec![resolve(folder, None, file.base)],
        Some(variants) if variants.is_empty() => {
            vec![Err(anyhow::anyhow!(empty_variants(&folder.name)))]
        }
        Some(variants) => variants
            .iter()
            .map(|(v, spec)| resolve(folder, Some(v), merge(&file.base, spec)))
            .collect(),
    }
}

/// Per top-level key the variant wins; tables merge one level deep, with
/// arrays and nested tables replaced whole.
fn merge(base: &toml::Table, variant: &toml::Table) -> toml::Table {
    let mut out = base.clone();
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
    folder: &ThemeFolder,
    variant: Option<&str>,
    mut merged: toml::Table,
) -> anyhow::Result<Theme> {
    let id = match variant {
        Some(v) => format!("{}:{v}", folder.name),
        None => folder.name.clone(),
    };

    let appearance = match merged.remove("appearance") {
        Some(toml::Value::String(s)) if s == "light" => Appearance::Light,
        Some(toml::Value::String(s)) if s == "dark" => Appearance::Dark,
        Some(other) => bail!("theme {id}: appearance must be \"light\" or \"dark\", found {other}"),
        None => bail!("theme {id}: appearance is not set"),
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
        appearance,
        palette,
        sections,
        dir: folder.dir.clone(),
        variant_dir: variant.map(|v| folder.dir.join(v)),
        warnings,
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const PALETTE: &str = "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#cba6f7\"\nblack = \"#45475a\"\nred = \"#f38ba8\"\ngreen = \"#a6e3a1\"\nyellow = \"#f9e2af\"\nblue = \"#89b4fa\"\nmagenta = \"#f5c2e7\"\ncyan = \"#94e2d5\"\nwhite = \"#bac2de\"\nbright_black = \"#585b70\"\nbright_red = \"#f38ba8\"\nbright_green = \"#a6e3a1\"\nbright_yellow = \"#f9e2af\"\nbright_blue = \"#89b4fa\"\nbright_magenta = \"#f5c2e7\"\nbright_cyan = \"#94e2d5\"\nbright_white = \"#a6adc8\"\n";

    pub fn write_theme(root: &Path, name: &str, body: &str) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("theme.toml"), body).unwrap();
        dir
    }

    pub fn catppuccin() -> String {
        format!(
            "appearance = \"dark\"\n\n[palette]\n{PALETTE}\n[zed]\ntheme = \"Mocha\"\nicon_theme = \"Mocha Icons\"\n\n[variants.mocha]\n\n[variants.latte]\nappearance = \"light\"\n\n[variants.latte.palette]\nbackground = \"#eff1f5\"\nforeground = \"#4c4f69\"\n\n[variants.latte.zed]\ntheme = \"Latte\"\n"
        )
    }

    pub fn everforest() -> String {
        format!("appearance = \"dark\"\n\n[palette]\n{PALETTE}\n[zed]\ntheme = \"Everforest\"\n")
    }

    fn setup() -> (tempfile::TempDir, Dirs, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_theme(&dirs.own_themes(), "catppuccin", &catppuccin());
        write_theme(&dirs.own_themes(), "everforest", &everforest());
        let store = Store::new(&dirs, &Lock::default());
        (tmp, dirs, store)
    }

    fn err(store: &Store, id: &str) -> String {
        format!("{:#}", store.resolve(id).unwrap_err())
    }

    #[test]
    fn resolved_theme_snapshot() {
        let (_tmp, _, store) = setup();
        let latte = store.resolve("catppuccin:latte").unwrap();
        insta::assert_snapshot!(serde_json::to_string_pretty(&latte).unwrap());
    }

    #[test]
    fn theme_without_variants() {
        let (_tmp, dirs, store) = setup();
        let t = store.resolve("everforest").unwrap();
        assert_eq!(t.id, "everforest");
        assert_eq!(t.sections["zed"]["theme"], "Everforest");
        assert_eq!(t.dirs(), [dirs.own_themes().join("everforest")]);
    }

    #[test]
    fn empty_variant_inherits() {
        let (_tmp, dirs, store) = setup();
        let mocha = store.resolve("catppuccin:mocha").unwrap();
        assert_eq!(mocha.appearance, Appearance::Dark);
        assert_eq!(mocha.sections["zed"]["theme"], "Mocha");
        let dir = dirs.own_themes().join("catppuccin");
        assert_eq!(mocha.dirs(), [dir.join("mocha"), dir]);
    }

    #[test]
    fn section_and_palette_merge_per_key() {
        let (_tmp, _, store) = setup();
        let latte = store.resolve("catppuccin:latte").unwrap();
        assert_eq!(latte.sections["zed"]["theme"], "Latte");
        assert_eq!(latte.sections["zed"]["icon_theme"], "Mocha Icons");
        assert_eq!(latte.palette["background"], "#eff1f5");
        assert_eq!(latte.palette["red"], "#f38ba8");
        assert!(latte.warnings.is_empty(), "{:?}", latte.warnings);
    }

    #[test]
    fn missing_appearance() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        write_theme(
            &dirs.own_themes(),
            "x",
            &format!("[palette]\n{PALETTE}\n[variants.a]\n"),
        );
        let e = err(&Store::new(&dirs, &Lock::default()), "x:a");
        assert!(e.contains("x:a") && e.contains("appearance"), "{e}");
    }

    #[test]
    fn old_format_names_the_fix() {
        let (_tmp, dirs, store) = setup();
        write_theme(
            &dirs.own_themes(),
            "old",
            &format!(
                "[defaults]\nappearance = \"dark\"\n[defaults.palette]\n{PALETTE}\n[variants.a]\n"
            ),
        );
        let e = err(&store, "old:a");
        assert!(
            e.contains("theme.toml") && e.contains("move the keys of [defaults] to the top level"),
            "{e}"
        );
        let (all, warnings) = store.list(None);
        assert_eq!(all.len(), 3);
        assert!(
            warnings.iter().any(|w| w.contains("[defaults]")),
            "{warnings:?}"
        );
    }

    #[test]
    fn old_wallpaper_sources_is_an_unknown_setting() {
        let (_tmp, dirs, store) = setup();
        let body = format!("wallpaper_sources = [\"nature\"]\n{}", everforest());
        write_theme(&dirs.own_themes(), "old", &body);
        let t = store.resolve("old").unwrap();
        assert!(
            t.warnings
                .iter()
                .any(|w| w.contains("\"wallpaper_sources\" is not a known setting")),
            "{:?}",
            t.warnings
        );
    }

    #[test]
    fn own_theme_wins_and_duplicates_reported() {
        let (_tmp, dirs, _) = setup();
        let body = catppuccin().replace("\"Latte\"", "\"Cloned\"");
        write_theme(&dirs.cloned_themes(), "catppuccin", &body);
        write_theme(&dirs.cloned_themes(), "nord", &body);
        write_theme(&dirs.cloned_themes(), "unlocked", &body);
        let store = Store::new(&dirs, &locked(&["catppuccin", "nord"]));
        assert_eq!(
            store.resolve("catppuccin:latte").unwrap().sections["zed"]["theme"],
            "Latte"
        );
        assert_eq!(
            store.resolve("nord:latte").unwrap().sections["zed"]["theme"],
            "Cloned"
        );
        assert_eq!(store.duplicates(), ["catppuccin"]);
        assert!(store.resolve("unlocked:latte").is_err());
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
    fn folders_skipped_with_reasons() {
        let (_tmp, dirs, store) = setup();
        std::fs::create_dir_all(dirs.own_themes().join("notes")).unwrap();
        write_theme(&dirs.own_themes(), "Bad Name", &catppuccin());
        write_theme(&dirs.own_themes(), "random", &everforest());
        let names: Vec<_> = store.folders().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["catppuccin", "everforest"]);
        let (_, warnings) = store.list(None);
        assert!(
            warnings.iter().any(|w| w.contains("Bad Name")),
            "{warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("`random` is not allowed as a theme name")),
            "{warnings:?}"
        );
        assert!(store.resolve("random").is_err());
    }

    #[test]
    fn list_sorted_filtered_and_warns_broken() {
        let (_tmp, dirs, store) = setup();
        write_theme(&dirs.own_themes(), "broken", "[variants.a]\n");
        write_theme(&dirs.own_themes(), "invalid", "not toml [");
        write_theme(&dirs.own_themes(), "empty", "[variants]\n");
        let (all, warnings) = store.list(None);
        let ids: Vec<_> = all.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["catppuccin:latte", "catppuccin:mocha", "everforest"]);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(
            warnings.iter().any(|w| w.contains("empty [variants]")),
            "{warnings:?}"
        );
        let (light, _) = store.list(Some(Appearance::Light));
        assert_eq!(light.len(), 1);
        assert_eq!(light[0].id, "catppuccin:latte");
    }

    #[test]
    fn random_avoids_current() {
        let (_tmp, _, store) = setup();
        for _ in 0..20 {
            let t = store
                .random(Some(Appearance::Dark), Some("catppuccin:mocha"))
                .unwrap();
            assert_eq!(t.id, "everforest");
        }
        assert_eq!(
            store
                .random(Some(Appearance::Light), Some("catppuccin:latte"))
                .unwrap()
                .id,
            "catppuccin:latte"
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
    fn variant_names_cannot_leave_the_theme() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let body = catppuccin().replace("[variants.mocha]", "[variants.\"../../x\"]");
        write_theme(&dirs.own_themes(), "evil", &body);
        let e = err(&Store::new(&dirs, &Lock::default()), "evil:latte");
        assert!(e.contains("../../x"), "{e}");
    }

    #[test]
    fn parse_id_shapes() {
        assert_eq!(parse_id("everforest"), Some(("everforest", None)));
        assert_eq!(
            parse_id("tokyo-night:day"),
            Some(("tokyo-night", Some("day")))
        );
        for bad in ["a:b:c", "a:", ":a", "", "nord/night", "Nord"] {
            assert_eq!(parse_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn unknown_ids() {
        let (_tmp, _, store) = setup();
        for id in ["nope:x", "catppuccin:frappe", "nope", "a:b:c", "a:"] {
            let e = err(&store, id);
            assert!(e.contains("themectl list"), "{e}");
        }
        let e = err(&store, "catppuccin/latte");
        assert!(
            e.contains("catppuccin/latte") && e.contains("themectl list"),
            "{e}"
        );
    }

    #[test]
    fn wrong_shape_ids_point_to_the_right_id() {
        let (_tmp, _, store) = setup();
        let e = err(&store, "catppuccin");
        assert!(
            e.contains("catppuccin:latte") && e.contains("catppuccin:mocha"),
            "{e}"
        );
        let e = err(&store, "everforest:dark");
        assert!(
            e.contains("has no variants") && e.contains("`everforest`"),
            "{e}"
        );
    }
}
