use std::path::PathBuf;

use anyhow::Context;
use etcetera::BaseStrategy;

/// Every folder themectl reads or writes. Tests build one from temp dirs.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// Shared through dotfiles: own themes, settings, lockfile.
    pub config: PathBuf,
    /// Per machine: cloned themes and plugins, state file.
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn detect() -> anyhow::Result<Self> {
        Self::from_env(|name| std::env::var_os(name).map(PathBuf::from))
    }

    fn from_env(var: impl Fn(&str) -> Option<PathBuf>) -> anyhow::Result<Self> {
        let base = etcetera::choose_base_strategy().context("cannot find the home directory")?;
        let config = var("THEMECTL_CONFIG_DIR")
            .unwrap_or_else(|| base.home_dir().join(".config").join("themectl"));
        let data = var("THEMECTL_DATA_DIR").unwrap_or_else(|| default_data(&base));
        let cache = var("THEMECTL_CACHE_DIR").unwrap_or_else(|| base.cache_dir().join("themectl"));
        Ok(Self {
            config,
            data,
            cache,
        })
    }

    pub fn own_themes(&self) -> PathBuf {
        self.config.join("themes")
    }

    pub fn cloned_themes(&self) -> PathBuf {
        self.data.join("themes")
    }

    pub fn plugins(&self) -> PathBuf {
        self.data.join("plugins")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("themectl.toml")
    }

    pub fn state_file(&self) -> PathBuf {
        self.data.join("state.toml")
    }

    pub fn shared_wallpapers(&self) -> PathBuf {
        self.config.join("shared_wallpapers")
    }

    pub fn assets(&self) -> PathBuf {
        self.cache.join("assets")
    }

    /// Removes downloaded assets only; on Windows the cache and data folders
    /// share `%LOCALAPPDATA%\themectl`.
    pub fn clear_cache(&self) -> anyhow::Result<bool> {
        let assets = self.assets();
        match std::fs::remove_dir_all(&assets) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e).with_context(|| format!("cannot remove {}", assets.display())),
        }
    }

    pub fn theme_roots(&self) -> [PathBuf; 2] {
        [self.own_themes(), self.cloned_themes()]
    }

    #[cfg(test)]
    pub fn under(root: &std::path::Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
            cache: root.join("cache"),
        }
    }
}

// etcetera's Windows data dir is %APPDATA%, the same as its config dir.
fn default_data(base: &impl BaseStrategy) -> PathBuf {
    if cfg!(windows) {
        base.cache_dir().join("themectl")
    } else {
        base.data_dir().join("themectl")
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn overrides_win() {
        let dirs = Dirs::from_env(|name| match name {
            "THEMECTL_CONFIG_DIR" => Some("/c".into()),
            "THEMECTL_DATA_DIR" => Some("/d".into()),
            "THEMECTL_CACHE_DIR" => Some("/k".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(dirs.config, PathBuf::from("/c"));
        assert_eq!(dirs.state_file(), PathBuf::from("/d").join("state.toml"));
        assert_eq!(dirs.assets(), PathBuf::from("/k").join("assets"));
    }

    #[test]
    fn config_defaults_to_dot_config() {
        let dirs = Dirs::from_env(|_| None).unwrap();
        assert!(dirs.config.ends_with(Path::new(".config").join("themectl")));
    }

    #[test]
    fn clear_cache_keeps_shared_data_folder() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("themectl");
        let dirs = Dirs {
            config: root.path().join("config"),
            data: shared.clone(),
            cache: shared.clone(),
        };
        std::fs::create_dir_all(dirs.assets()).unwrap();
        std::fs::write(dirs.assets().join("x.png"), "x").unwrap();
        std::fs::write(dirs.state_file(), "theme = \"a/b\"").unwrap();
        assert!(dirs.clear_cache().unwrap());
        assert!(!dirs.assets().exists());
        assert!(dirs.state_file().exists());
        assert!(!dirs.clear_cache().unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn windows_data_is_local_appdata() {
        let dirs = Dirs::from_env(|_| None).unwrap();
        let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap());
        assert_eq!(dirs.data, local.join("themectl"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_data_is_xdg() {
        if std::env::var_os("XDG_DATA_HOME").is_none() {
            let dirs = Dirs::from_env(|_| None).unwrap();
            assert!(dirs.data.ends_with(".local/share/themectl"));
        }
    }
}
