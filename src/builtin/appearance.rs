use std::time::Instant;

use crate::plugin::manifest::Platform;
use crate::plugin::target::{CheckError, Ctx, Env, Hooks, Target};

pub struct SystemAppearance;

impl Target for SystemAppearance {
    fn name(&self) -> &str {
        "system-appearance"
    }
    fn platforms(&self) -> &[Platform] {
        &super::PLATFORMS
    }
    fn palette(&self) -> bool {
        false
    }
    fn load(&self, _: &Env, _: Instant) -> anyhow::Result<Box<dyn Hooks>> {
        Ok(Box::new(AppearanceHooks))
    }
}

struct AppearanceHooks;

impl Hooks for AppearanceHooks {
    fn supports(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<Option<bool>> {
        Ok(Some(true))
    }
    fn check(&mut self, _: &Ctx, _: Instant) -> Result<(), CheckError> {
        Ok(())
    }
    fn apply(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Vec<String>> {
        let dark = ctx.theme.appearance == "dark";
        if os::already(dark, deadline)? {
            return Ok(Vec::new());
        }
        os::set_dark(dark, deadline)?;
        Ok(vec![format!(
            "{} mode",
            if dark { "dark" } else { "light" }
        )])
    }
    fn reset(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn set_script(dark: bool) -> String {
    format!(
        "tell application \"System Events\" to tell appearance preferences to set dark mode to {dark}"
    )
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const GET_SCRIPT: &str =
    "tell application \"System Events\" to tell appearance preferences to get dark mode";

/// `AppsUseLightTheme` and `SystemUsesLightTheme` hold 1 for light.
#[cfg_attr(not(windows), allow(dead_code))]
fn registry_value(dark: bool) -> u32 {
    u32::from(!dark)
}

/// True when every registry value already has the wanted mode.
#[cfg_attr(not(windows), allow(dead_code))]
fn already_set(values: &[Option<u32>], dark: bool) -> bool {
    values.iter().all(|v| *v == Some(registry_value(dark)))
}

#[cfg(target_os = "macos")]
mod os {
    use std::time::Instant;

    pub fn already(dark: bool, deadline: Instant) -> anyhow::Result<bool> {
        Ok((super::super::osascript(super::GET_SCRIPT, deadline)? == "true") == dark)
    }

    pub fn set_dark(dark: bool, deadline: Instant) -> anyhow::Result<()> {
        super::super::osascript(&super::set_script(dark), deadline).map(|_| ())
    }
}

#[cfg(windows)]
mod os {
    use std::time::Instant;

    use anyhow::bail;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE, WM_THEMECHANGED,
    };

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const VALUES: [&str; 2] = ["AppsUseLightTheme", "SystemUsesLightTheme"];

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn read(value: &str) -> Option<u32> {
        let (key, value) = (wide(KEY), wide(value));
        let mut data = 0u32;
        let mut size = 4u32;
        // SAFETY: pointers are valid for the call; `data` holds 4 bytes.
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut data).cast(),
                &mut size,
            )
        };
        (err == 0).then_some(data)
    }

    pub fn already(dark: bool, _: Instant) -> anyhow::Result<bool> {
        let values: Vec<_> = VALUES.iter().map(|v| read(v)).collect();
        Ok(super::already_set(&values, dark))
    }

    pub fn set_dark(dark: bool, _: Instant) -> anyhow::Result<()> {
        let key = wide(KEY);
        let data = super::registry_value(dark);
        for value in VALUES {
            let name = wide(value);
            // SAFETY: pointers are valid for the call; `data` is 4 bytes.
            let err = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_DWORD,
                    (&raw const data).cast(),
                    4,
                )
            };
            if err != 0 {
                bail!("cannot write {value} in the registry (error {err})");
            }
        }
        let topic = wide("ImmersiveColorSet");
        // SAFETY: `topic` outlives the calls; a null result pointer is allowed.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                topic.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                100,
                std::ptr::null_mut(),
            );
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_THEMECHANGED,
                0,
                0,
                SMTO_ABORTIFHUNG,
                100,
                std::ptr::null_mut(),
            );
        }
        Ok(())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod os {
    use std::time::Instant;

    pub fn already(_: bool, deadline: Instant) -> anyhow::Result<bool> {
        super::super::unsupported(deadline)
    }

    pub fn set_dark(_: bool, deadline: Instant) -> anyhow::Result<()> {
        super::super::unsupported(deadline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts() {
        assert!(set_script(true).ends_with("set dark mode to true"));
        assert!(set_script(false).ends_with("set dark mode to false"));
        assert!(GET_SCRIPT.ends_with("get dark mode"));
    }

    #[test]
    fn registry_values() {
        assert_eq!(registry_value(true), 0);
        assert_eq!(registry_value(false), 1);
    }

    #[test]
    fn always_supported_and_reset_does_nothing() {
        let mut hooks = AppearanceHooks;
        let ctx = crate::plugin::target::tests::test_ctx(None);
        let soon = Instant::now();
        assert_eq!(hooks.supports(&ctx, soon).unwrap(), Some(true));
        hooks.reset(&ctx, soon).unwrap();
    }

    #[test]
    fn already_set_needs_both_values() {
        assert!(already_set(&[Some(1), Some(1)], false));
        assert!(already_set(&[Some(0), Some(0)], true));
        assert!(!already_set(&[Some(1), Some(0)], false));
        assert!(!already_set(&[Some(1), Some(0)], true));
        assert!(!already_set(&[Some(1), None], false));
    }
}
