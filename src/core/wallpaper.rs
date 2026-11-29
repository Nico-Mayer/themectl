use std::path::{Path, PathBuf};

use super::dirs::Dirs;
use super::store::{Appearance, Store, Theme, valid_name};

/// Wallpaper files for `theme`, sorted and without duplicates.
pub fn candidates(theme: &Theme, dirs: &Dirs, store: &Store) -> Vec<PathBuf> {
    let mut out = files(&theme.variant_dir().join("wallpaper"));
    let mut shared = vec![theme.family_dir.join("wallpaper")];
    for source in &theme.wallpaper_sources {
        match source.split_once('/') {
            Some((family, variant)) if valid_name(variant) => {
                if let Some(dir) = store.family_dir(family) {
                    shared.push(dir.join(variant).join("wallpaper"));
                }
            }
            None if valid_name(source) => shared.push(dirs.shared_wallpapers().join(source)),
            _ => tracing::warn!(
                "theme {}: wallpaper source \"{source}\" is not a theme id or folder name",
                theme.id
            ),
        }
    }
    let fitting = match theme.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    for dir in shared {
        out.extend(files(&dir));
        out.extend(files(&dir.join(fitting)));
    }
    out.sort();
    out.dedup();
    out
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_image(p))
        .collect()
}

fn is_image(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png") || (cfg!(target_os = "macos") && ext == "heic")
}

/// A random candidate other than `current` when another one exists.
pub fn pick(candidates: &[PathBuf], current: Option<&Path>) -> Option<PathBuf> {
    let others: Vec<&PathBuf> = candidates
        .iter()
        .filter(|c| Some(c.as_path()) != current)
        .collect();
    let pool = if others.is_empty() {
        candidates.iter().collect()
    } else {
        others
    };
    (!pool.is_empty()).then(|| pool[fastrand::usize(..pool.len())].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::store::Store;
    use crate::core::store::tests::{catppuccin, write_family};

    fn touch(path: PathBuf) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "img").unwrap();
        path
    }

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn folders_and_appearance_subfolders() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let fam = write_family(&dirs.own_themes(), "catppuccin", &catppuccin());
        let nord = write_family(&dirs.cloned_themes(), "nord", &catppuccin());
        touch(fam.join("latte/wallpaper/own.png"));
        touch(fam.join("latte/wallpaper/dark/still-own.png"));
        touch(fam.join("wallpaper/light/a.png"));
        touch(fam.join("wallpaper/dark/b.png"));
        touch(fam.join("wallpaper/c.JPG"));
        touch(fam.join("wallpaper/README.md"));
        touch(dirs.shared_wallpapers().join("city/d.jpeg"));
        touch(dirs.shared_wallpapers().join("city/dark/e.png"));
        touch(nord.join("polar/wallpaper/f.png"));

        let store = Store::new(&dirs, &crate::core::store::tests::locked(&["nord"]));
        let mut latte = store.resolve("catppuccin/latte").unwrap();
        latte.wallpaper_sources.push("nord/polar".into());
        latte.wallpaper_sources.push("missing".into());
        latte.wallpaper_sources.push("../../outside".into());
        touch(tmp.path().join("outside/wallpaper/g.png"));
        touch(tmp.path().join("config/outside/h.png"));
        let found = names(&candidates(&latte, &dirs, &store));
        for want in ["own.png", "a.png", "c.JPG", "d.jpeg", "f.png"] {
            assert!(
                found.contains(&want.to_string()),
                "{want} missing in {found:?}"
            );
        }
        for not in [
            "b.png",
            "e.png",
            "README.md",
            "still-own.png",
            "g.png",
            "h.png",
        ] {
            assert!(!found.contains(&not.to_string()), "{not} in {found:?}");
        }
    }

    #[test]
    fn heic_only_on_macos() {
        assert_eq!(is_image(Path::new("x.HEIC")), cfg!(target_os = "macos"));
    }

    #[test]
    fn pick_avoids_current() {
        let a = PathBuf::from("a.png");
        let b = PathBuf::from("b.png");
        for _ in 0..20 {
            assert_eq!(pick(&[a.clone(), b.clone()], Some(&a)), Some(b.clone()));
        }
        assert_eq!(pick(std::slice::from_ref(&a), Some(&a)), Some(a.clone()));
        assert_eq!(pick(&[], None), None);
    }
}
