pub mod asset;
pub mod color;
pub mod edit;
pub mod exec;
pub mod fs;
pub mod paths;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use rquickjs::{Ctx, Exception, Function, Object};

/// Source of the `themectl` module. It wraps the native functions that
/// [`install`] puts on `globalThis.__themectl_native`.
pub const MODULE_SOURCE: &str = include_str!("themectl.js");

/// Per-plugin state shared by the host and the native functions.
pub struct State {
    pub name: String,
    pub dir: PathBuf,
    pub assets: PathBuf,
    pub theme_dirs: Vec<PathBuf>,
    pub theme_id: String,
    pub paths: paths::Paths,
    pub in_hook: Cell<bool>,
    pub deadline: Cell<Instant>,
    pub tracker: RefCell<fs::Tracker>,
}

impl State {
    fn guard(&self, what: &str) -> anyhow::Result<()> {
        if !self.in_hook.get() {
            bail!("{what} cannot be called while the plugin loads; call it inside a hook");
        }
        Ok(())
    }

    fn path(&self, input: &str) -> anyhow::Result<PathBuf> {
        let path = PathBuf::from(paths::expand(input, &self.paths.home)?);
        if !path.is_absolute() {
            bail!("path \"{input}\" must be absolute; start it with ~ or a variable like $HOME");
        }
        Ok(path)
    }

    fn remaining(&self) -> Duration {
        self.deadline
            .get()
            .saturating_duration_since(Instant::now())
    }

    fn edit(
        &self,
        path: &str,
        changes: &str,
        apply: fn(&str, &serde_json::Map<String, serde_json::Value>) -> anyhow::Result<String>,
    ) -> anyhow::Result<()> {
        let path = self.path(path)?;
        let changes: serde_json::Value = serde_json::from_str(changes)?;
        let Some(changes) = changes.as_object() else {
            bail!("changes must be an object");
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e).with_context(|| format!("cannot read {}", path.display())),
        };
        let edited =
            apply(&text, changes).with_context(|| format!("cannot edit {}", path.display()))?;
        self.tracker.borrow_mut().record(&path);
        fs::write_atomic(&path, edited.as_bytes())?;
        Ok(())
    }
}

fn js<T>(cx: &Ctx<'_>, result: anyhow::Result<T>) -> rquickjs::Result<T> {
    result.map_err(|e| Exception::throw_message(cx, &format!("{e:#}")))
}

/// Defines `globalThis.__themectl_native` for the `themectl` module.
pub fn install<'js>(cx: &Ctx<'js>, state: Rc<State>) -> rquickjs::Result<()> {
    let n = Object::new(cx.clone())?;
    let str_path = |p: &Path| p.to_string_lossy().into_owned();
    n.set("home", str_path(&state.paths.home))?;
    n.set("config", str_path(&state.paths.config))?;
    n.set("data", str_path(&state.paths.data))?;
    n.set("cache", str_path(&state.paths.cache))?;

    macro_rules! func {
        ($name:literal, |$cx:ident, $s:ident $(, $arg:ident : $ty:ty)*| $body:expr) => {{
            let $s = state.clone();
            n.set(
                $name,
                Function::new(cx.clone(), move |$cx: Ctx<'js>, $($arg: $ty),*| {
                    // The closure gives `?` in `$body` something to return from.
                    #[allow(clippy::redundant_closure_call)]
                    let result: anyhow::Result<_> = (|| $body)();
                    js(&$cx, result)
                })?,
            )?;
        }};
    }

    macro_rules! pure {
        ($name:literal, |$cx:ident $(, $arg:ident : $ty:ty)*| $body:expr) => {{
            n.set(
                $name,
                Function::new(cx.clone(), move |$cx: Ctx<'js>, $($arg: $ty),*| js(&$cx, $body))?,
            )?;
        }};
    }

    func!("expand", |cx, s, p: String| paths::expand(
        &p,
        &s.paths.home
    ));

    func!("fsRead", |cx, s, p: String| {
        s.guard("fs.read")?;
        let path = s.path(&p)?;
        std::fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))
    });
    func!("fsWrite", |cx, s, p: String, content: String| {
        s.guard("fs.write")?;
        let path = s.path(&p)?;
        s.tracker.borrow_mut().record(&path);
        fs::write_atomic(&path, content.as_bytes()).map(|_| ())
    });
    func!("fsRemove", |cx, s, p: String| {
        s.guard("fs.remove")?;
        let path = s.path(&p)?;
        s.tracker.borrow_mut().record(&path);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).with_context(|| format!("cannot remove {}", path.display()))
            }
            _ => Ok(()),
        }
    });
    func!("fsTouch", |cx, s, p: String| {
        s.guard("fs.touch")?;
        fs::touch(&s.path(&p)?)
    });
    func!("fsExists", |cx, s, p: String| {
        s.guard("fs.exists")?;
        Ok(s.path(&p)?.exists())
    });

    func!("editToml", |cx, s, p: String, changes: String| {
        s.guard("edit.toml")?;
        s.edit(&p, &changes, edit::edit_toml)
    });
    func!("editJsonc", |cx, s, p: String, changes: String| {
        s.guard("edit.jsonc")?;
        s.edit(&p, &changes, edit::edit_jsonc)
    });

    func!("exec", |cx,
                   s,
                   cmd: String,
                   args: String,
                   timeout_ms: f64| {
        s.guard("exec")?;
        let args: Vec<String> = serde_json::from_str(&args)?;
        let timeout = (timeout_ms >= 0.0)
            .then(|| Duration::try_from_secs_f64(timeout_ms / 1000.0).ok())
            .flatten();
        let out = exec::exec(&cmd, &args, timeout, s.deadline.get())?;
        Ok(serde_json::to_string(&out)?)
    });
    pure!("which", |cx, name: String| {
        anyhow::Ok(exec::which(&name).map(|p| p.to_string_lossy().into_owned()))
    });

    func!("asset", |cx, s, src: String, from_theme: bool| {
        s.guard("asset")?;
        let base = if from_theme {
            asset::Base::Theme {
                dirs: &s.theme_dirs,
                id: &s.theme_id,
            }
        } else {
            asset::Base::Plugin(&s.dir)
        };
        let path = asset::asset(&src, base, &s.assets, s.remaining())?;
        Ok(path.to_string_lossy().into_owned())
    });

    pure!("mix", |cx, a: String, b: String, t: f64| color::mix(
        &a, &b, t
    ));
    pure!("lighten", |cx, c: String, amount: f64| color::lighten(
        &c, amount
    ));
    pure!("darken", |cx, c: String, amount: f64| color::darken(
        &c, amount
    ));
    pure!("alpha", |cx, c: String, a: f64| color::alpha(&c, a));
    pure!("luminance", |cx, c: String| color::luminance(&c));

    func!("log", |cx, s, level: i32, message: String| {
        let plugin = s.name.as_str();
        match level {
            0 => tracing::debug!(plugin, "{message}"),
            1 => tracing::info!(plugin, "{message}"),
            _ => tracing::warn!(plugin, "{message}"),
        }
        Ok(())
    });

    cx.globals().set("__themectl_native", n)
}
