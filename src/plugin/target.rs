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
    pub env: Env,
}

/// Folders a target needs while loaded.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// Download cache for `asset`; `None` uses the default cache folder.
    pub assets: Option<PathBuf>,
    /// Variant folder, then family folder, for `asset(src, { from: "theme" })`.
    pub theme_dirs: Vec<PathBuf>,
    /// `family/variant`, for messages.
    pub theme_id: String,
}

/// A plugin or builtin before it is loaded. Loading happens on the worker
/// thread because a JS runtime cannot move between threads.
pub trait Target: Send + Sync {
    fn name(&self) -> &str;
    fn platforms(&self) -> &[Platform];
    fn palette(&self) -> bool;
    fn load(&self, env: &Env, deadline: Instant) -> anyhow::Result<Box<dyn Hooks>>;
}

pub trait Hooks {
    /// `None` when the target has no own `supports`; the default applies.
    fn supports(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Option<bool>>;
    fn check(&mut self, ctx: &Ctx, deadline: Instant) -> Result<(), CheckError>;
    /// Returns what changed: file paths, or settings such as "dark mode".
    fn apply(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<Vec<String>>;
    fn reset(&mut self, ctx: &Ctx, deadline: Instant) -> anyhow::Result<()>;
}

#[derive(Debug)]
pub enum CheckError {
    Unhealthy(String),
    Failed(anyhow::Error),
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Applied { changed: Vec<String> },
    Unchanged,
    Skipped { reason: SkipReason },
    Failed { error: String },
}

#[derive(Debug, PartialEq)]
pub enum SkipReason {
    Unsupported,
    Unhealthy(String),
}

#[derive(Default)]
pub struct RunOptions<'a> {
    pub enabled: Option<&'a [String]>,
}

/// Runs every enabled target for the current platform in parallel and
/// returns one outcome per target that ran, in input order.
pub fn run_all(
    targets: &[Box<dyn Target>],
    opts: &RunOptions,
    input_for: impl Fn(&str) -> Input + Sync,
) -> Vec<(String, Outcome)> {
    in_parallel(targets, opts, input_for, run_one, || Outcome::Failed {
        error: "crashed while running".into(),
    })
}

/// Whether a target is enabled and active on this platform.
pub fn is_active(target: &dyn Target, opts: &RunOptions) -> (bool, bool) {
    let enabled = opts
        .enabled
        .is_none_or(|list| list.iter().any(|n| n == target.name()));
    (enabled, target.platforms().contains(&Platform::current()))
}

fn in_parallel<T: Send>(
    targets: &[Box<dyn Target>],
    opts: &RunOptions,
    input_for: impl Fn(&str) -> Input + Sync,
    run: fn(&dyn Target, &Input) -> T,
    crashed: impl Fn() -> T,
) -> Vec<(String, T)> {
    let active: Vec<&dyn Target> = targets
        .iter()
        .map(|t| t.as_ref())
        .filter(|t| {
            let (enabled, on) = is_active(*t, opts);
            if enabled && !on {
                tracing::debug!(plugin = t.name(), "not active on {}", Platform::current());
            }
            enabled && on
        })
        .collect();

    std::thread::scope(|s| {
        let handles: Vec<_> = active
            .iter()
            .map(|&t| {
                let input = input_for(t.name());
                s.spawn(move || run(t, &input))
            })
            .collect();
        active
            .iter()
            .zip(handles)
            .map(|(t, h)| (t.name().to_string(), h.join().unwrap_or_else(|_| crashed())))
            .collect()
    })
}

/// What `doctor` reports for one target. Runs no `apply` or `reset`.
#[derive(Debug, PartialEq)]
pub struct Diagnosis {
    pub supported: Result<bool, String>,
    pub check: Result<(), String>,
}

pub fn diagnose(
    targets: &[Box<dyn Target>],
    opts: &RunOptions,
    input_for: impl Fn(&str) -> Input + Sync,
) -> Vec<(String, Diagnosis)> {
    in_parallel(targets, opts, input_for, diagnose_one, || Diagnosis {
        supported: Err("crashed while running".into()),
        check: Err("crashed while running".into()),
    })
}

fn diagnose_one(target: &dyn Target, input: &Input) -> Diagnosis {
    let deadline = || Instant::now() + HOOK_TIMEOUT;
    let mut hooks = match target.load(&input.env, deadline()) {
        Ok(h) => h,
        Err(e) => {
            let msg = format!("{e:#}");
            return Diagnosis {
                supported: Err(msg.clone()),
                check: Err(msg),
            };
        }
    };
    Diagnosis {
        supported: is_supported(target, hooks.as_mut(), input).map_err(|e| format!("{e:#}")),
        check: match hooks.check(&input.ctx, deadline()) {
            Ok(()) => Ok(()),
            Err(CheckError::Unhealthy(msg)) => Err(msg),
            Err(CheckError::Failed(e)) => Err(format!("{e:#}")),
        },
    }
}

fn is_supported(target: &dyn Target, hooks: &mut dyn Hooks, input: &Input) -> anyhow::Result<bool> {
    let ctx = &input.ctx;
    if target.palette() && ctx.section.is_none() && input.palette_never {
        return Ok(false);
    }
    Ok(match hooks.supports(ctx, Instant::now() + HOOK_TIMEOUT)? {
        Some(v) => v,
        None => ctx.section.is_some() || (target.palette() && !input.palette_never),
    })
}

fn run_one(target: &dyn Target, input: &Input) -> Outcome {
    let ctx = &input.ctx;
    let deadline = || Instant::now() + HOOK_TIMEOUT;
    let failed = |e: anyhow::Error| Outcome::Failed {
        error: format!("{e:#}"),
    };

    let mut hooks = match target.load(&input.env, deadline()) {
        Ok(h) => h,
        Err(e) => return failed(e),
    };

    let supported = match is_supported(target, hooks.as_mut(), input) {
        Ok(v) => v,
        Err(e) => return failed(e),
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
        fn load(&self, _: &Env, _: Instant) -> anyhow::Result<Box<dyn Hooks>> {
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
        fn apply(&mut self, _: &Ctx, _: Instant) -> anyhow::Result<Vec<String>> {
            self.0.calls.lock().unwrap().push("apply");
            if let Some(d) = self.0.sleep {
                std::thread::sleep(d);
            }
            if self.0.fail_apply {
                anyhow::bail!("boom");
            }
            Ok(if self.0.changes {
                vec!["/tmp/out".to_string()]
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
            env: Env::default(),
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
                changed: vec!["/tmp/out".to_string()]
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
        };
        let out = run_all(&targets, &opts, |_| Input {
            ctx: test_ctx(Some(serde_json::json!({}))),
            palette_never: false,
            env: Env::default(),
        });
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, "ghostty");
    }

    #[test]
    fn diagnose_never_applies_or_resets() {
        let healthy = Fake {
            supports: Some(false),
            ..Fake::new("a")
        };
        let unhealthy = Fake {
            unhealthy: Some("not installed"),
            ..Fake::new("b")
        };
        let targets: Vec<Box<dyn Target>> =
            vec![Box::new(healthy.clone()), Box::new(unhealthy.clone())];
        let out = diagnose(&targets, &RunOptions::default(), |_| Input {
            ctx: test_ctx(Some(serde_json::json!({}))),
            palette_never: false,
            env: Env::default(),
        });
        assert_eq!(
            out[0].1,
            Diagnosis {
                supported: Ok(false),
                check: Ok(())
            }
        );
        assert_eq!(out[1].1.check, Err("not installed".into()));
        for t in [healthy, unhealthy] {
            assert!(
                !t.calls().contains(&"apply") && !t.calls().contains(&"reset"),
                "{:?}",
                t.calls()
            );
        }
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
