use std::path::PathBuf;

use anyhow::{Context, bail};
use etcetera::BaseStrategy;

pub struct Paths {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn detect() -> anyhow::Result<Self> {
        let base = etcetera::choose_base_strategy().context("cannot find the home directory")?;
        Ok(Self {
            home: base.home_dir().to_path_buf(),
            config: base.config_dir(),
            data: base.data_dir(),
            cache: base.cache_dir(),
        })
    }
}

pub fn home() -> anyhow::Result<PathBuf> {
    Ok(Paths::detect()?.home)
}

/// Expands a leading `~`, `$VAR`, `${VAR}` and, on Windows, `%VAR%`.
pub fn expand(input: &str, home: &std::path::Path) -> anyhow::Result<String> {
    expand_with(input, home, |name| std::env::var(name).ok())
}

fn expand_with(
    input: &str,
    home: &std::path::Path,
    var: impl Fn(&str) -> Option<String>,
) -> anyhow::Result<String> {
    let mut out = String::new();
    let rest = if input == "~" {
        out.push_str(&home.to_string_lossy());
        ""
    } else if let Some(rest) = input
        .strip_prefix("~/")
        .or_else(|| cfg!(windows).then(|| input.strip_prefix("~\\")).flatten())
    {
        out.push_str(&home.to_string_lossy());
        out.push(std::path::MAIN_SEPARATOR);
        rest
    } else {
        input
    };

    let lookup = |name: &str| {
        var(name).ok_or_else(|| anyhow::anyhow!("environment variable {name} is not set"))
    };
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '$' && chars.get(i + 1) == Some(&'{') {
            let Some(end) = chars[i + 2..].iter().position(|&c| c == '}') else {
                bail!("unclosed ${{ in {input}");
            };
            let name: String = chars[i + 2..i + 2 + end].iter().collect();
            out.push_str(&lookup(&name)?);
            i += end + 3;
        } else if c == '$' && chars.get(i + 1).is_some_and(|c| is_var_start(*c)) {
            let len = chars[i + 1..]
                .iter()
                .take_while(|c| is_var_char(**c))
                .count();
            let name: String = chars[i + 1..i + 1 + len].iter().collect();
            out.push_str(&lookup(&name)?);
            i += len + 1;
        } else if cfg!(windows) && c == '%' {
            match chars[i + 1..].iter().position(|&c| c == '%') {
                Some(end)
                    if end > 0 && chars[i + 1..i + 1 + end].iter().all(|c| is_var_char(*c)) =>
                {
                    let name: String = chars[i + 1..i + 1 + end].iter().collect();
                    out.push_str(&lookup(&name)?);
                    i += end + 2;
                }
                _ => {
                    out.push(c);
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

fn is_var_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_var_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn env(name: &str) -> Option<String> {
        match name {
            "XDG" => Some("/x".into()),
            "APPDATA" => Some("C:\\AppData".into()),
            _ => None,
        }
    }

    fn exp(input: &str) -> anyhow::Result<String> {
        expand_with(input, Path::new("/home/me"), env)
    }

    #[test]
    fn home() {
        assert_eq!(exp("~").unwrap(), "/home/me");
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            exp("~/.config/ghostty").unwrap(),
            format!("/home/me{sep}.config/ghostty")
        );
        assert_eq!(exp("~user/x").unwrap(), "~user/x");
    }

    #[test]
    fn variables() {
        assert_eq!(exp("$XDG/a").unwrap(), "/x/a");
        assert_eq!(exp("${XDG}a").unwrap(), "/xa");
        assert_eq!(exp("cost $5").unwrap(), "cost $5");
    }

    #[test]
    fn unset_variable_is_named() {
        let err = exp("$NOPE/x").unwrap_err().to_string();
        assert!(err.contains("NOPE"), "{err}");
    }

    #[cfg(windows)]
    #[test]
    fn windows_percent_variables() {
        assert_eq!(exp("%APPDATA%\\x").unwrap(), "C:\\AppData\\x");
        assert_eq!(exp("100%").unwrap(), "100%");
        assert!(exp("%NOPE%").is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn percent_is_literal_off_windows() {
        assert_eq!(exp("%APPDATA%").unwrap(), "%APPDATA%");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_config_defaults_to_dot_config() {
        if std::env::var_os("XDG_CONFIG_HOME").is_none() {
            let p = Paths::detect().unwrap();
            assert_eq!(p.config, p.home.join(".config"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_config_is_roaming_appdata() {
        let p = Paths::detect().unwrap();
        assert_eq!(p.config, PathBuf::from(std::env::var("APPDATA").unwrap()));
    }
}
