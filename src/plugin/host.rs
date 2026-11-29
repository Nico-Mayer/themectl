use std::cell::{Cell, RefCell};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use anyhow::{Context as _, anyhow};
use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Error, Module, Object, Runtime, Value};

use super::api::{self, State};
use super::manifest::{self, Manifest, Platform};
use super::target::{self, CheckError, Env, Hooks, Target};

const MODULE_NAME: &str = "themectl";
const EXPORTS_KEY: &str = "__themectl_plugin";
pub const HOOK_NAMES: &[&str] = &["apply", "check", "supports", "reset"];

/// Opens a plugin directory. A plugin that cannot be read still becomes a
/// target, so it is reported as failed without stopping the others.
pub fn open(dir: &Path) -> Box<dyn Target> {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    match manifest::read(&dir) {
        Ok(manifest) => Box::new(JsPlugin { dir, manifest }),
        Err(error) => Box::new(Broken {
            name: dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            error: format!("{error:#}"),
        }),
    }
}

pub struct JsPlugin {
    dir: PathBuf,
    manifest: Manifest,
}

impl Target for JsPlugin {
    fn name(&self) -> &str {
        &self.manifest.name
    }
    fn platforms(&self) -> &[Platform] {
        &self.manifest.platforms
    }
    fn palette(&self) -> bool {
        self.manifest.palette
    }
    fn load(&self, env: &Env, deadline: Instant) -> anyhow::Result<Box<dyn Hooks>> {
        Ok(Box::new(JsHooks::load(
            &self.dir,
            &self.manifest.name,
            env,
            deadline,
        )?))
    }
}

/// A target that only reports `error` when it runs.
pub fn broken(name: &str, error: String) -> Box<dyn Target> {
    Box::new(Broken {
        name: name.to_string(),
        error,
    })
}

struct Broken {
    name: String,
    error: String,
}

impl Target for Broken {
    fn name(&self) -> &str {
        &self.name
    }
    fn platforms(&self) -> &[Platform] {
        &Platform::ALL
    }
    fn palette(&self) -> bool {
        false
    }
    fn load(&self, _: &Env, _: Instant) -> anyhow::Result<Box<dyn Hooks>> {
        Err(anyhow!("{}", self.error))
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{what} did not finish within {:.1}s", budget.as_secs_f64())]
struct TimedOut {
    what: String,
    budget: std::time::Duration,
}

pub struct JsHooks {
    // Dropped before the runtime it belongs to.
    context: Context,
    _runtime: Runtime,
    state: Rc<State>,
}

impl JsHooks {
    pub fn load(dir: &Path, name: &str, env: &Env, deadline: Instant) -> anyhow::Result<Self> {
        // Imports are checked against this root; `absolute` keeps `..` on Unix.
        let dir = &normalize(dir);
        let paths = api::paths::Paths::detect()?;
        let state = Rc::new(State {
            name: name.to_string(),
            dir: dir.to_path_buf(),
            assets: env
                .assets
                .clone()
                .unwrap_or_else(|| paths.cache.join("themectl").join("assets")),
            theme_dirs: env.theme_dirs.clone(),
            theme_id: env.theme_id.clone(),
            paths,
            in_hook: Cell::new(false),
            deadline: Cell::new(deadline),
            tracker: RefCell::new(Default::default()),
        });

        let runtime = Runtime::new()?;
        let s = state.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= s.deadline.get())));
        runtime.set_loader(
            PluginResolver {
                root: dir.to_path_buf(),
            },
            PluginLoader,
        );
        let context = Context::full(&runtime)?;

        let hooks = Self {
            context,
            _runtime: runtime,
            state,
        };
        let entry = dir.join("index.js").to_string_lossy().into_owned();
        hooks.run("loading", deadline, |cx| {
            api::install(cx, hooks.state.clone())
                .catch(cx)
                .map_err(caught)?;
            let exports: Object = Module::import(cx, entry.as_str())
                .catch(cx)
                .map_err(caught)?
                .finish()
                .catch(cx)
                .map_err(caught)?;
            cx.globals().set(EXPORTS_KEY, exports)?;
            Ok(())
        })?;
        Ok(hooks)
    }

    /// Problems with the exported hooks, for `plugin check`.
    pub fn export_problems(&self) -> Vec<String> {
        self.context.with(|cx| {
            let Ok(exports) = cx.globals().get::<_, Object>(EXPORTS_KEY) else {
                return vec!["index.js has no exports".into()];
            };
            let mut problems = Vec::new();
            for hook in HOOK_NAMES {
                let value: Value = exports
                    .get(*hook)
                    .unwrap_or_else(|_| Value::new_undefined(cx.clone()));
                if value.is_undefined() {
                    if *hook == "apply" {
                        problems.push("index.js does not export an apply function".into());
                    }
                } else if !value.is_function() {
                    problems.push(format!("index.js exports {hook}, but it is not a function"));
                }
            }
            problems
        })
    }

    fn run<T>(
        &self,
        what: &str,
        deadline: Instant,
        f: impl for<'js> FnOnce(&Ctx<'js>) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        let budget = deadline.saturating_duration_since(Instant::now());
        self.state.deadline.set(deadline);
        let result = self.context.with(|cx| f(&cx));
        result.map_err(|e| {
            if Instant::now() >= deadline {
                anyhow::Error::new(TimedOut {
                    what: what.to_string(),
                    budget,
                })
            } else {
                e
            }
        })
    }

    /// Calls an exported hook. `Ok(None)` when the plugin does not export it.
    fn call<T>(
        &mut self,
        hook: &str,
        ctx: &target::Ctx,
        deadline: Instant,
        convert: impl for<'js> FnOnce(Value<'js>) -> anyhow::Result<T>,
    ) -> anyhow::Result<Option<T>> {
        let json = serde_json::to_string(ctx)?;
        self.state.in_hook.set(true);
        let result = self.run(hook, deadline, |cx| {
            let exports: Object = cx.globals().get(EXPORTS_KEY)?;
            let value: Value = exports.get(hook)?;
            if value.is_undefined() {
                return Ok(None);
            }
            let Some(func) = value.as_function() else {
                anyhow::bail!("{hook} is exported but is not a function");
            };
            let arg = cx.json_parse(json)?;
            let mut ret: Value = func.call((arg,)).catch(cx).map_err(caught)?;
            if let Some(promise) = ret.as_promise() {
                ret = promise.finish().catch(cx).map_err(caught)?;
            }
            convert(ret).map(Some)
        });
        self.state.in_hook.set(false);
        result
    }

    fn changed(&self) -> Vec<String> {
        let files = self.state.tracker.borrow_mut().finish();
        files.iter().map(|p| p.display().to_string()).collect()
    }
}

fn caught(e: CaughtError<'_>) -> anyhow::Error {
    match e {
        CaughtError::Exception(ex) => {
            let message = ex.message().unwrap_or_else(|| "unknown error".into());
            let stack = ex.stack().unwrap_or_default();
            tracing::debug!("{stack}");
            let is_syntax = ex
                .get::<_, String>("name")
                .is_ok_and(|n| n == "SyntaxError");
            match first_location(&stack).filter(|_| is_syntax) {
                Some(at) => anyhow!("syntax error: {message} ({at})"),
                None => anyhow!("{message}"),
            }
        }
        CaughtError::Value(v) => match v.as_string().and_then(|s| s.to_string().ok()) {
            Some(s) => anyhow!("{s}"),
            None => anyhow!("{v:?}"),
        },
        CaughtError::Error(e) => anyhow!("{e}"),
    }
}

/// `index.js:1:25` from the first frame of a QuickJS stack.
fn first_location(stack: &str) -> Option<String> {
    let frame = stack.lines().next()?.trim().strip_prefix("at ")?;
    let frame = frame
        .rsplit_once('(')
        .map_or(frame, |(_, inner)| inner.trim_end_matches(')'));
    let file = frame.rsplit(['/', '\\']).next()?;
    Some(file.to_string())
}

impl Hooks for JsHooks {
    fn supports(&mut self, ctx: &target::Ctx, deadline: Instant) -> anyhow::Result<Option<bool>> {
        let result = self.call("supports", ctx, deadline, |v| {
            v.as_bool().context("supports must return true or false")
        });
        self.changed();
        result
    }

    fn check(&mut self, ctx: &target::Ctx, deadline: Instant) -> Result<(), CheckError> {
        let result = self.call("check", ctx, deadline, |_| Ok(()));
        self.changed();
        match result {
            Ok(_) => Ok(()),
            Err(e) if e.is::<TimedOut>() => Err(CheckError::Failed(e)),
            Err(e) => Err(CheckError::Unhealthy(format!("{e:#}"))),
        }
    }

    fn apply(&mut self, ctx: &target::Ctx, deadline: Instant) -> anyhow::Result<Vec<String>> {
        self.changed();
        let result = self.call("apply", ctx, deadline, |_| Ok(()));
        let changed = self.changed();
        result?.context("index.js does not export an apply function")?;
        Ok(changed)
    }

    fn reset(&mut self, ctx: &target::Ctx, deadline: Instant) -> anyhow::Result<()> {
        let result = self.call("reset", ctx, deadline, |_| Ok(()));
        self.changed();
        result.map(|_| ())
    }
}

struct PluginResolver {
    root: PathBuf,
}

impl Resolver for PluginResolver {
    fn resolve<'js>(
        &mut self,
        _: &Ctx<'js>,
        base: &str,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        if name == MODULE_NAME {
            return Ok(name.into());
        }
        let path = if name.starts_with("./") || name.starts_with("../") {
            Path::new(base).parent().unwrap_or(&self.root).join(name)
        } else {
            PathBuf::from(name)
        };
        let path = normalize(&path);
        if path.is_absolute() && path.starts_with(&self.root) {
            Ok(path.to_string_lossy().into_owned())
        } else {
            Err(Error::new_resolving_message(
                base,
                name,
                "plugins can only import \"themectl\" and files inside their own directory",
            ))
        }
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

struct PluginLoader;

impl Loader for PluginLoader {
    fn load<'js>(
        &mut self,
        cx: &Ctx<'js>,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js>> {
        if name == MODULE_NAME {
            return Module::declare(cx.clone(), name, api::MODULE_SOURCE);
        }
        let source = std::fs::read(name)?;
        Module::declare(cx.clone(), name, source)
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
