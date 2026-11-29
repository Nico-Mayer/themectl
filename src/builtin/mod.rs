pub mod appearance;
pub mod wallpaper;

use crate::plugin::manifest::Platform;
use crate::plugin::target::Target;

pub const NAMES: [&str; 2] = ["system-appearance", "wallpaper"];

const PLATFORMS: [Platform; 2] = [Platform::Macos, Platform::Windows];

pub fn targets() -> Vec<Box<dyn Target>> {
    vec![
        Box::new(appearance::SystemAppearance),
        Box::new(wallpaper::Wallpaper),
    ]
}

/// Runs an AppleScript snippet and returns its trimmed output.
#[cfg(target_os = "macos")]
fn osascript(script: &str, deadline: std::time::Instant) -> anyhow::Result<String> {
    let out =
        crate::plugin::api::exec::exec("osascript", &["-e".into(), script.into()], None, deadline)?;
    if out.code != 0 {
        anyhow::bail!("osascript failed: {}", out.stderr.trim());
    }
    Ok(out.stdout.trim().to_string())
}

/// AppleScript string literal for `s`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn unsupported<T>(_: std::time::Instant) -> anyhow::Result<T> {
    anyhow::bail!("not supported on this platform")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applescript_quoting() {
        assert_eq!(applescript_string(r#"/a "b"\c"#), r#""/a \"b\"\\c""#);
    }

    #[test]
    fn only_macos_and_windows() {
        for t in targets() {
            assert_eq!(t.platforms(), PLATFORMS);
        }
    }

    // Elsewhere this would change the real desktop.
    #[cfg(target_os = "linux")]
    #[test]
    fn silent_on_linux() {
        use crate::plugin::target::tests::test_ctx;
        use crate::plugin::target::{Env, Input, RunOptions, run_all};

        let out = run_all(&targets(), &RunOptions::default(), |_| Input {
            ctx: test_ctx(None),
            palette_never: false,
            env: Env::default(),
        });
        assert!(out.is_empty(), "{out:?}");
    }
}
