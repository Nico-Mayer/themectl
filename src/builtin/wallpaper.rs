use std::path::Path;
use std::time::Instant;

use anyhow::Context;

use crate::plugin::manifest::Platform;
use crate::plugin::target::{CheckError, Ctx, Env, Hooks, Target};

pub struct Wallpaper;

impl Target for Wallpaper {
    fn name(&self) -> &str {
        "wallpaper"
    }
    fn platforms(&self) -> &[Platform] {
        &super::PLATFORMS
    }
    fn palette(&self) -> bool {
        false
    }
    fn load(&self, _: &Env, _: Instant) -> anyhow::Result<Box<dyn Hooks>> {
        Ok(Box::new(WallpaperHooks))
    }
}

struct WallpaperHooks;

impl Hooks for WallpaperHooks {
    fn supports(&mut self, ctx: &Ctx, _: Instant) -> anyhow::Result<Option<bool>> {
        Ok(Some(ctx.wallpaper.is_some()))
    }
    fn check(&mut self, _: &Ctx, _: Instant) -> Result<(), CheckError> {
        Ok(())
    }
    fn apply(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Vec<String>> {
        let wanted = ctx.wallpaper.as_deref().context("no wallpaper chosen")?;
        if !needs_set(os::current(deadline)?.as_deref(), wanted) {
            return Ok(Vec::new());
        }
        os::set(Path::new(wanted), deadline)?;
        Ok(vec![wanted.to_string()])
    }
    fn reset(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<()> {
        Ok(())
    }
}

fn needs_set(current: Option<&str>, wanted: &str) -> bool {
    !current.is_some_and(|c| same_file(c, wanted))
}

fn same_file(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn set_script(path: &Path) -> String {
    format!(
        "tell application \"System Events\" to tell every desktop to set picture to {}",
        super::applescript_string(&path.to_string_lossy())
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const GET_SCRIPT: &str = "tell application \"System Events\" to get picture of desktop 1";

#[cfg(target_os = "macos")]
mod os {
    use std::path::Path;
    use std::time::Instant;

    pub fn current(deadline: Instant) -> anyhow::Result<Option<String>> {
        let out = super::super::osascript(super::GET_SCRIPT, deadline)?;
        Ok((!out.is_empty()).then_some(out))
    }

    pub fn set(path: &Path, deadline: Instant) -> anyhow::Result<()> {
        super::super::osascript(&super::set_script(path), deadline).map(|_| ())
    }
}

#[cfg(windows)]
mod os {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::Instant;

    use anyhow::bail;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
        SystemParametersInfoW,
    };

    pub fn current(_: Instant) -> anyhow::Result<Option<String>> {
        let mut buf = [0u16; 1024];
        // SAFETY: `buf` holds the number of u16s passed as its size.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                buf.len() as u32,
                buf.as_mut_ptr().cast(),
                0,
            )
        };
        if ok == 0 {
            return Ok(None);
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = String::from_utf16_lossy(&buf[..len]);
        Ok((!path.is_empty()).then_some(path))
    }

    pub fn set(path: &Path, _: Instant) -> anyhow::Result<()> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated path that outlives the call.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                wide.as_mut_ptr().cast(),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
        };
        if ok == 0 {
            bail!(
                "cannot set the wallpaper to {}: {}",
                path.display(),
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod os {
    use std::path::Path;
    use std::time::Instant;

    pub fn current(deadline: Instant) -> anyhow::Result<Option<String>> {
        super::super::unsupported(deadline)
    }

    pub fn set(_: &Path, deadline: Instant) -> anyhow::Result<()> {
        super::super::unsupported(deadline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::target::tests::test_ctx;

    #[test]
    fn supported_only_with_a_wallpaper() {
        let mut ctx = test_ctx(None);
        let now = Instant::now();
        assert_eq!(WallpaperHooks.supports(&ctx, now).unwrap(), Some(false));
        ctx.wallpaper = Some("/x/a.png".into());
        assert_eq!(WallpaperHooks.supports(&ctx, now).unwrap(), Some(true));
        WallpaperHooks.reset(&ctx, now).unwrap();
    }

    #[test]
    fn script_quotes_path() {
        assert_eq!(
            set_script(Path::new("/x/my \"pic\".png")),
            "tell application \"System Events\" to tell every desktop to set picture to \"/x/my \\\"pic\\\".png\""
        );
    }

    #[test]
    fn same_file_rules() {
        assert!(same_file("/a/b.png", "/a/b.png"));
        assert_eq!(same_file("C:\\A.png", "c:\\a.png"), cfg!(windows));
    }

    #[test]
    fn set_only_when_different() {
        assert!(needs_set(None, "/a.png"));
        assert!(needs_set(Some("/b.png"), "/a.png"));
        assert!(!needs_set(Some("/a.png"), "/a.png"));
    }
}
