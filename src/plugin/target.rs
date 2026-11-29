use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::manifest::Platform;

pub const HOOK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Serialize)]
pub struct ThemeInfo {
    pub family: String,
    pub variant: String,
    pub appearance: String,
}

/// The value every hook receives as `ctx`.
#[derive(Debug, Clone, Serialize)]
pub struct Ctx {
    pub theme: ThemeInfo,
    pub section: Option<serde_json::Value>,
    pub palette: BTreeMap<String, String>,
    pub settings: serde_json::Map<String, serde_json::Value>,
    pub wallpaper: Option<String>,
    pub platform: Platform,
}

/// What the core knows about one target for this run.
pub struct Input {
    pub ctx: Ctx,
    pub palette_never: bool,
}

/// A plugin or builtin before it is loaded. Loading happens on the worker
/// thread because a JS runtime cannot move between threads.
pub trait Target: Send + Sync {
    fn name(&self) -> &str;
    fn platforms(&self) -> &[Platform];
    fn palette(&self) -> bool;
    fn load(&self, deadline: Instant) -> anyhow::Result<Box<dyn Hooks>>;
}

pub trait Hooks {
    /// `None` when the target has no own `supports`; the default applies.
    fn supports(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Option<bool>>;
    fn check(&mut self, ctx: &Ctx, deadline: Instant) -> Result<(), CheckError>;
    /// Returns the files whose content changed.
    fn apply(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Vec<PathBuf>>;
    fn reset(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<()>;
}

#[derive(Debug)]
pub enum CheckError {
    Unhealthy(String),
    Failed(anyhow::Error),
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Applied { changed: Vec<PathBuf> },
    Unchanged,
    Skipped { reason: SkipReason },
    Failed { error: String },
}

#[derive(Debug, PartialEq)]
pub enum SkipReason {
    Unsupported,
    Unhealthy(String),
}

pub struct RunOptions<'a> {
    pub enabled: Option<&'a [String]>,
    pub timeout: Duration,
}

impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            enabled: None,
            timeout: HOOK_TIMEOUT,
        }
    }
}

/// Runs every enabled target for the current platform in parallel and
/// returns one outcome per target that ran, in input order.
pub fn run_all(
    targets: &[Box<dyn Target>],
    opts: &RunOptions,
    input_for: impl Fn(&str) -> Input + Sync,
) -> Vec<(String, Outcome)> {
    let platform = Platform::current();
    let active: Vec<&dyn Target> = targets
        .iter()
        .map(|t| t.as_ref())
        .filter(|t| {
            opts.enabled
                .is_none_or(|list| list.iter().any(|n| n == t.name()))
        })
        .filter(|t| {
            let on = t.platforms().contains(&platform);
            if !on {
                tracing::debug!(plugin = t.name(), "not active on {platform}");
            }
            on
        })
        .collect();

    std::thread::scope(|s| {
        let handles: Vec<_> = active
            .iter()
            .map(|&t| {
                let input = input_for(t.name());
                s.spawn(move || run_one(t, &input, opts.timeout))
            })
            .collect();
        active
            .iter()
            .zip(handles)
            .map(|(t, h)| {
                let outcome = h.join().unwrap_or_else(|_| Outcome::Failed {
                    error: "crashed while running".into(),
                });
                (t.name().to_string(), outcome)
            })
            .collect()
    })
}

fn run_one(target: &dyn Target, input: &Input, timeout: Duration) -> Outcome {
    let ctx = &input.ctx;
    let deadline = || Instant::now() + timeout;
    let failed = |e: anyhow::Error| Outcome::Failed {
        error: format!("{e:#}"),
    };

    let mut hooks = match target.load(deadline()) {
        Ok(h) => h,
        Err(e) => return failed(e),
    };

    let never = target.palette() && ctx.section.is_none() && input.palette_never;
    let supported = if never {
        false
    } else {
        match hooks.supports(ctx, deadline()) {
            Ok(Some(v)) => v,
            Ok(None) => ctx.section.is_some() || (target.palette() && !input.palette_never),
            Err(e) => return failed(e),
        }
    };

    if !supported {
        return match hooks.reset(ctx, deadline()) {
            Ok(()) => Outcome::Skipped {
                reason: SkipReason::Unsupported,
            },
            Err(e) => failed(e),
        };
    }

    match hooks.check(ctx, deadline()) {
        Ok(()) => {}
        Err(CheckError::Unhealthy(msg)) => {
            return Outcome::Skipped {
                reason: SkipReason::Unhealthy(msg),
            };
        }
        Err(CheckError::Failed(e)) => return failed(e),
    }

    match hooks.apply(ctx, deadline()) {
        Ok(changed) if changed.is_empty() => Outcome::Unchanged,
        Ok(changed) => Outcome::Applied { changed },
        Err(e) => failed(e),
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    pub fn test_ctx(section: Option<serde_json::Value>) -> Ctx {
        Ctx {
            theme: ThemeInfo {
                family: "test".into(),
                variant: "dark".into(),
                appearance: "dark".into(),
            },
            section,
            palette: BTreeMap::from([("background".into(), "#000000".into())]),
            settings: Default::default(),
            wallpaper: None,
            platform: Platform::current(),
        }
    }

    #[derive(Clone, Default)]
    struct Fake {
        name: &'static str,
        platforms: Option<Vec<Platform>>,
        palette: bool,
        supports: Option<bool>,
        unhealthy: Option<&'static str>,
        fail_apply: bool,
        fail_load: bool,
        changes: bool,
        sleep: Option<Duration>,
        calls: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Fake {
        fn new(name: &'static str) -> Self {
            Self {
                name,
                ..Default::default()
            }
        }
        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }
    }

    struct FakeHooks(Fake);

    impl Target for Fake {
        fn name(&self) -> &str {
            self.name
        }
        fn platforms(&self) -> &[Platform] {
            self.platforms.as_deref().unwrap_or(&Platform::ALL)
        }
        fn palette(&self) -> bool {
            self.palette
        }
        fn load(&self, _: Instant) -> anyhow::Result<Box<dyn Hooks>> {
            if self.fail_load {
                anyhow::bail!("syntax error");
            }
            Ok(Box::new(FakeHooks(self.clone())))
        }
    }

    impl Hooks for FakeHooks {
        fn supports(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<Option<bool>> {
            self.0.calls.lock().unwrap().push("supports");
            Ok(self.0.supports)
        }
        fn check(&mut self, _: &Ctx, _: Instant) -> Result<(), CheckError> {
            self.0.calls.lock().unwrap().push("check");
            match self.0.unhealthy {
                Some(msg) => Err(CheckError::Unhealthy(msg.into())),
                None => Ok(()),
            }
        }
        fn apply(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<Vec<PathBuf>> {
            self.0.calls.lock().unwrap().push("apply");
            if let Some(d) = self.0.sleep {
                std::thread::sleep(d);
            }
            if self.0.fail_apply {
                anyhow::bail!("boom");
            }
            Ok(if self.0.changes {
                vec![PathBuf::from("/tmp/out")]
            } else {
                vec![]
            })
        }
        fn reset(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<()> {
            self.0.calls.lock().unwrap().push("reset");
            Ok(())
        }
    }

    fn run(targets: Vec<Fake>, section: bool, never: bool) -> Vec<(String, Outcome)> {
        let boxed: Vec<Box<dyn Target>> = targets
            .into_iter()
            .map(|t| Box::new(t) as Box<dyn Target>)
            .collect();
        run_all(&boxed, &RunOptions::default(), |_| Input {
            ctx: test_ctx(section.then(|| serde_json::json!({}))),
            palette_never: never,
        })
    }

    #[test]
    fn supported_and_healthy_applies() {
        let t = Fake {
            changes: true,
            ..Fake::new("a")
        };
        let out = run(vec![t.clone()], true, false);
        assert_eq!(
            out[0].1,
            Outcome::Applied {
                changed: vec![PathBuf::from("/tmp/out")]
            }
        );
        assert_eq!(t.calls(), ["supports", "check", "apply"]);
    }

    #[test]
    fn unsupported_resets_and_skips() {
        let t = Fake {
            supports: Some(false),
            ..Fake::new("a")
        };
        let out = run(vec![t.clone()], true, false);
        assert_eq!(
            out[0].1,
            Outcome::Skipped {
                reason: SkipReason::Unsupported
            }
        );
        assert_eq!(t.calls(), ["supports", "reset"]);
    }

    #[test]
    fn default_supports_uses_section() {
        let t = Fake::new("a");
        assert_eq!(run(vec![t.clone()], true, false)[0].1, Outcome::Unchanged);
        let out = run(vec![t], false, false);
        assert!(matches!(out[0].1, Outcome::Skipped { .. }));
    }

    #[test]
    fn default_supports_palette_fallback() {
        let t = Fake {
            palette: true,
            ..Fake::new("a")
        };
        assert_eq!(run(vec![t.clone()], false, false)[0].1, Outcome::Unchanged);
        assert!(matches!(
            run(vec![t], false, true)[0].1,
            Outcome::Skipped { .. }
        ));
    }

    #[test]
    fn palette_never_overrides_own_supports() {
        let t = Fake {
            palette: true,
            supports: Some(true),
            ..Fake::new("a")
        };
        let out = run(vec![t.clone()], false, true);
        assert!(matches!(out[0].1, Outcome::Skipped { .. }));
        assert_eq!(t.calls(), ["reset"]);
    }

    #[test]
    fn unhealthy_skips_without_failing() {
        let t = Fake {
            supports: Some(true),
            unhealthy: Some("ghostty is not installed"),
            ..Fake::new("a")
        };
        let out = run(vec![t.clone()], true, false);
        assert_eq!(
            out[0].1,
            Outcome::Skipped {
                reason: SkipReason::Unhealthy("ghostty is not installed".into())
            }
        );
        assert_eq!(t.calls(), ["supports", "check"]);
    }

    #[test]
    fn failure_is_isolated() {
        let bad = Fake {
            fail_apply: true,
            ..Fake::new("nvim")
        };
        let good = Fake {
            changes: true,
            ..Fake::new("ghostty")
        };
        let out = run(vec![bad, good], true, false);
        assert_eq!(out[0].0, "nvim");
        assert!(matches!(&out[0].1, Outcome::Failed { error } if error == "boom"));
        assert!(matches!(out[1].1, Outcome::Applied { .. }));
    }

    #[test]
    fn load_failure_is_isolated() {
        let bad = Fake {
            fail_load: true,
            ..Fake::new("nvim")
        };
        let out = run(vec![bad, Fake::new("ghostty")], true, false);
        assert!(matches!(&out[0].1, Outcome::Failed { error } if error.contains("syntax")));
        assert_eq!(out[1].1, Outcome::Unchanged);
    }

    #[test]
    fn other_platform_is_silent() {
        let other = Platform::ALL
            .into_iter()
            .find(|p| *p != Platform::current())
            .unwrap();
        let t = Fake {
            platforms: Some(vec![other]),
            ..Fake::new("a")
        };
        assert!(run(vec![t.clone()], true, false).is_empty());
        assert!(t.calls().is_empty());
    }

    #[test]
    fn enable_list_limits() {
        let targets: Vec<Box<dyn Target>> =
            vec![Box::new(Fake::new("ghostty")), Box::new(Fake::new("nvim"))];
        let enabled = vec!["ghostty".to_string()];
        let opts = RunOptions {
            enabled: Some(&enabled),
            ..Default::default()
        };
        let out = run_all(&targets, &opts, |_| Input {
            ctx: test_ctx(Some(serde_json::json!({}))),
            palette_never: false,
        });
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "ghostty");
    }

    #[test]
    fn targets_run_in_parallel() {
        let slow = |name| Fake {
            sleep: Some(Duration::from_millis(300)),
            ..Fake::new(name)
        };
        let start = Instant::now();
        let out = run(vec![slow("a"), slow("b")], true, false);
        assert_eq!(out.len(), 2);
        assert!(start.elapsed() < Duration::from_millis(550));
    }
}
