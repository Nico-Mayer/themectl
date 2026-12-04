use std::path::{Path, PathBuf};

use super::store::{Appearance, Theme};

/// Wallpaper files for `theme`, sorted and without duplicates.
pub fn candidates(theme: &Theme) -> Vec<PathBuf> {
    let mut out = theme
        .variant_dir
        .as_ref()
        .map(|dir| files(&dir.join("wallpaper")))
        .unwrap_or_default();
    let shared = theme.dir.join("wallpaper");
    let fitting = match theme.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    out.extend(files(&shared));
    out.extend(files(&shared.join(fitting)));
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
    use crate::core::dirs::Dirs;
    use crate::core::store::Store;
    use crate::core::store::tests::{catppuccin, everforest, write_theme};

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
    fn variant_and_theme_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let cat = write_theme(&dirs.own_themes(), "catppuccin", &catppuccin());
        let nord = write_theme(&dirs.own_themes(), "nord", &catppuccin());
        touch(cat.join("latte/wallpaper/own.png"));
        touch(cat.join("latte/wallpaper/dark/still-own.png"));
        touch(cat.join("wallpaper/light/a.png"));
        touch(cat.join("wallpaper/dark/b.png"));
        touch(cat.join("wallpaper/c.JPG"));
        touch(cat.join("wallpaper/README.md"));
        touch(cat.join("mocha/wallpaper/other-variant.png"));
        touch(nord.join("latte/wallpaper/other-theme.png"));
        touch(tmp.path().join("config/shared_wallpapers/d.png"));

        let store = Store::new(&dirs, &Default::default());
        let mut found = names(&candidates(&store.resolve("catppuccin:latte").unwrap()));
        found.sort();
        assert_eq!(found, ["a.png", "c.JPG", "own.png"]);
    }

    #[test]
    fn theme_without_variants() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let dir = write_theme(&dirs.own_themes(), "everforest", &everforest());
        touch(dir.join("wallpaper/a.png"));
        touch(dir.join("wallpaper/dark/b.png"));
        touch(dir.join("wallpaper/light/c.png"));
        let store = Store::new(&dirs, &Default::default());
        let mut found = names(&candidates(&store.resolve("everforest").unwrap()));
        found.sort();
        assert_eq!(found, ["a.png", "b.png"]);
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
