use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::plugin::target::tests::test_ctx;
use crate::plugin::target::{Env, Input, Outcome, RunOptions, SkipReason, run_all};

fn plugin(name: &str, index: &str, extra: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let manifest = format!("name = \"{name}\"\napi = 1\ndescription = \"test\"\n");
    std::fs::write(dir.path().join("plugin.toml"), manifest).unwrap();
    std::fs::write(dir.path().join("index.js"), index).unwrap();
    for (file, content) in extra {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(10)
}

fn load(dir: &Path) -> anyhow::Result<JsHooks> {
    JsHooks::load(
        &std::path::absolute(dir).unwrap(),
        "test",
        &Env::default(),
        soon(),
    )
}

fn ctx_with(settings: serde_json::Value) -> target::Ctx {
    let mut ctx = test_ctx(Some(serde_json::json!({ "a": 1 })));
    ctx.settings = settings.as_object().unwrap().clone();
    ctx
}

fn run_one(dirs: &[&Path]) -> Vec<(String, Outcome)> {
    let targets: Vec<_> = dirs.iter().map(|d| open(d)).collect();
    run_all(&targets, &RunOptions::default(), |_| Input {
        ctx: test_ctx(Some(serde_json::json!({}))),
        palette_never: false,
        env: Env::default(),
    })
}

#[test]
fn relative_import_works() {
    let dir = plugin(
        "a",
        "import { x } from './lib/x.js'; export function supports() { return x; }",
        &[("lib/x.js", "export const x = true;")],
    );
    let mut hooks = load(dir.path()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}

#[test]
fn plugin_path_with_dot_dot_loads() {
    let dir = plugin(
        "a",
        "import { x } from './x.js'; export function supports() { return x; }",
        &[("x.js", "export const x = true;")],
    );
    let root = std::path::absolute(dir.path()).unwrap();
    let detour = root.join("sub").join("..");
    std::fs::create_dir(root.join("sub")).unwrap();
    let mut hooks = JsHooks::load(&detour, "a", &Env::default(), soon()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}

#[test]
fn import_outside_plugin_fails() {
    let outer = tempfile::tempdir().unwrap();
    std::fs::write(outer.path().join("evil.js"), "export const x = 1;").unwrap();
    let inner = outer.path().join("p");
    std::fs::create_dir(&inner).unwrap();
    std::fs::write(
        inner.join("index.js"),
        "import { x } from '../evil.js'; export function apply() {}",
    )
    .unwrap();
    let err = load(&inner).err().unwrap().to_string();
    assert!(err.contains("evil.js"), "{err}");
}

#[test]
fn bare_import_fails() {
    let dir = plugin(
        "a",
        "import fs from 'node:fs'; export function apply() {}",
        &[],
    );
    let err = load(dir.path()).err().unwrap().to_string();
    assert!(err.contains("node:fs"), "{err}");
}

#[test]
fn syntax_error_is_a_failed_outcome() {
    let bad = plugin("nvim", "export function apply( {", &[]);
    let good = plugin("ghostty", "export function apply() {}", &[]);
    let out = run_one(&[bad.path(), good.path()]);
    assert!(matches!(&out[0].1, Outcome::Failed { .. }), "{out:?}");
    assert_eq!(out[1].1, Outcome::Unchanged);
}

#[test]
fn hook_results() {
    let dir = plugin(
        "a",
        "export function supports(ctx) { return ctx.section.a === 1; }
         export function check() { throw 'ghostty is not installed'; }
         export function apply() { throw new Error('boom'); }",
        &[],
    );
    let mut hooks = load(dir.path()).unwrap();
    let ctx = ctx_with(serde_json::json!({}));
    assert_eq!(hooks.supports(&ctx, soon()).unwrap(), Some(true));
    assert!(matches!(
        hooks.check(&ctx, soon()),
        Err(CheckError::Unhealthy(m)) if m == "ghostty is not installed"
    ));
    assert_eq!(hooks.apply(&ctx, soon()).unwrap_err().to_string(), "boom");
    hooks.reset(&ctx, soon()).unwrap();
}

#[test]
fn non_boolean_supports_fails() {
    let dir = plugin(
        "a",
        "export function supports() { return 'yes'; } export function apply() {}",
        &[],
    );
    let err = load(dir.path())
        .unwrap()
        .supports(&test_ctx(None), soon())
        .unwrap_err();
    assert!(err.to_string().contains("true or false"));
}

#[test]
fn missing_supports_is_none() {
    let dir = plugin("a", "export function apply() {}", &[]);
    let mut hooks = load(dir.path()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), None);
}

#[test]
fn apply_reports_changed_files() {
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("theme.conf");
    let dir = plugin(
        "a",
        "import { fs } from 'themectl';
         export function apply(ctx) { fs.write(ctx.settings.out, 'bg = ' + ctx.palette.background); }",
        &[],
    );
    let mut hooks = load(dir.path()).unwrap();
    let ctx = ctx_with(serde_json::json!({ "out": file }));
    assert_eq!(hooks.apply(&ctx, soon()).unwrap(), vec![file.clone()]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "bg = #000000");
    assert!(hooks.apply(&ctx, soon()).unwrap().is_empty());
}

#[test]
fn endless_loop_at_load_times_out() {
    let dir = plugin("a", "while (true) {} export function apply() {}", &[]);
    let deadline = Instant::now() + Duration::from_millis(300);
    let err = JsHooks::load(
        &std::path::absolute(dir.path()).unwrap(),
        "a",
        &Env::default(),
        deadline,
    )
    .err()
    .unwrap();
    assert!(err.is::<TimedOut>(), "{err}");
}

#[test]
fn endless_loop_in_hooks_times_out() {
    let dir = plugin(
        "a",
        "export function check() { while (true) {} } export function apply() { for (;;) {} }",
        &[],
    );
    let mut hooks = load(dir.path()).unwrap();
    let ctx = test_ctx(None);
    let short = || Instant::now() + Duration::from_millis(300);
    let err = hooks.apply(&ctx, short()).unwrap_err();
    assert!(err.to_string().contains("did not finish"), "{err}");
    assert!(matches!(
        hooks.check(&ctx, short()),
        Err(CheckError::Failed(_))
    ));
}

#[test]
fn no_side_effects_while_loading() {
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("x");
    let js = format!(
        "import {{ fs }} from 'themectl'; fs.write({:?}, 'x'); export function apply() {{}}",
        file.to_string_lossy()
    );
    let dir = plugin("a", &js, &[]);
    let err = load(dir.path()).err().unwrap().to_string();
    assert!(err.contains("while the plugin loads"), "{err}");
    assert!(!file.exists());
}

#[test]
fn pure_helpers_work_while_loading() {
    let dir = plugin(
        "a",
        "import { color, paths } from 'themectl';
         const c = color.mix('#000000', '#ffffff', 0.5);
         const h = paths.home;
         export function supports() { return c === '#808080' && h.length > 0; }",
        &[],
    );
    let mut hooks = load(dir.path()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}

#[test]
fn globals_do_not_leak() {
    let a = plugin("a", "export function apply() { globalThis.x = 1; }", &[]);
    let b = plugin(
        "b",
        "export function apply() { if (globalThis.x !== undefined) throw new Error('leak'); }",
        &[],
    );
    let out = run_one(&[a.path(), b.path()]);
    assert_eq!(out[1].1, Outcome::Unchanged, "{out:?}");
}

#[test]
fn unhealthy_through_run_all() {
    let dir = plugin(
        "a",
        "export function check() { throw 'not installed'; } export function apply() {}",
        &[],
    );
    let out = run_one(&[dir.path()]);
    assert_eq!(
        out[0].1,
        Outcome::Skipped {
            reason: SkipReason::Unhealthy("not installed".into())
        }
    );
}

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(data)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn log_carries_plugin_name() {
    let buf = Buf::default();
    let writer = buf.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let dir = plugin(
        "a",
        "import { log } from 'themectl'; export function apply() { log.warn('font not found'); }",
        &[],
    );
    tracing::subscriber::with_default(subscriber, || {
        let path = std::path::absolute(dir.path()).unwrap();
        let mut hooks = JsHooks::load(&path, "ghostty", &Env::default(), soon()).unwrap();
        hooks.apply(&test_ctx(None), soon()).unwrap();
    });
    let out = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(
        out.contains("WARN") && out.contains("ghostty") && out.contains("font not found"),
        "{out}"
    );
}

/// Names declared in `declare module "themectl"`, as `fs.write` or `exec`.
fn declared_names(dts: &str) -> Vec<String> {
    let body = &dts[dts.find("declare module \"themectl\"").unwrap()..];
    let mut names = Vec::new();
    let mut block: Option<String> = None;
    for line in body.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("export const ") {
            block = Some(rest.split(':').next().unwrap().to_string());
        } else if let Some(rest) = line.strip_prefix("export function ") {
            names.push(rest.split('(').next().unwrap().to_string());
        } else if line == "};" {
            block = None;
        } else if let Some(obj) = &block {
            let member = line.trim_start_matches("readonly ");
            let end = member.find(['(', ':', '<']).unwrap_or(0);
            let name = &member[..end];
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                names.push(format!("{obj}.{name}"));
            }
        }
    }
    names.sort();
    names
}

#[test]
fn declarations_match_the_module() {
    let dir = plugin(
        "a",
        "import * as t from 'themectl';
         export const names = JSON.stringify(Object.keys(t).flatMap(k =>
           typeof t[k] === 'function' ? [k] : Object.keys(t[k]).map(m => k + '.' + m)).sort());
         export function apply() {}",
        &[],
    );
    let hooks = load(dir.path()).unwrap();
    let exported: Vec<String> = hooks.context.with(|cx| {
        let exports: Object = cx.globals().get(EXPORTS_KEY).unwrap();
        serde_json::from_str(&exports.get::<_, String>("names").unwrap()).unwrap()
    });
    let mut exported = exported;
    exported.sort();
    assert_eq!(declared_names(crate::plugin::TYPES), exported);
}

#[test]
fn drift_test_notices_a_missing_declaration() {
    let dts = crate::plugin::TYPES.replace("    exists(path: string): boolean;\n", "");
    assert!(!declared_names(&dts).contains(&"fs.exists".to_string()));
    assert!(declared_names(crate::plugin::TYPES).contains(&"fs.exists".to_string()));
}

#[test]
fn example_plugin_end_to_end() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/example-plugin");
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("example-terminal");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "# my settings\nfont = \"Iosevka\"\n",
    )
    .unwrap();

    let mut ctx = test_ctx(None);
    for key in ["foreground", "cursor", "selection"] {
        ctx.palette.insert(key.into(), "#ffffff".into());
    }
    ctx.settings
        .insert("config_dir".into(), serde_json::json!(config));
    let targets = vec![open(&example)];
    let run = || {
        run_all(&targets, &RunOptions::default(), |_| Input {
            ctx: ctx.clone(),
            palette_never: false,
            env: Env::default(),
        })
    };

    let first = run();
    let theme = config.join("themes/themectl.toml");
    match &first[0].1 {
        Outcome::Applied { changed } => assert_eq!(changed.len(), 2, "{changed:?}"),
        other => panic!("{other:?}"),
    }
    assert!(
        std::fs::read_to_string(&theme)
            .unwrap()
            .contains("selection = \"#ffffff80\"")
    );
    let settings = std::fs::read_to_string(config.join("config.toml")).unwrap();
    assert!(
        settings.starts_with("# my settings\nfont = \"Iosevka\"\ntheme = \"themectl\""),
        "{settings}"
    );

    assert_eq!(run()[0].1, Outcome::Unchanged);
}

#[test]
fn touch_alone_is_unchanged() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("settings.json");
    std::fs::write(&file, "{}").unwrap();
    let dir = plugin(
        "a",
        "import { fs } from 'themectl';
         export function apply(ctx) {
           if (typeof fs.touch !== 'function') throw new Error('no fs.touch');
           fs.touch(ctx.settings.file);
           fs.touch(ctx.settings.file + '.missing');
         }",
        &[],
    );
    let targets = vec![open(dir.path())];
    let out = run_all(&targets, &RunOptions::default(), |_| Input {
        ctx: ctx_with(serde_json::json!({ "file": file.display().to_string() })),
        palette_never: false,
        env: Env::default(),
    });
    assert_eq!(out[0].1, Outcome::Unchanged, "{out:?}");
    assert_eq!(std::fs::read(&file).unwrap(), b"{}");
    assert!(!home.path().join("settings.json.missing").exists());
}

#[test]
fn infinite_exec_timeout_does_not_crash() {
    let dir = plugin(
        "a",
        "import { exec } from 'themectl';
         export function apply() { exec('git', ['--version'], { timeout: Infinity }); }",
        &[],
    );
    load(dir.path())
        .unwrap()
        .apply(&test_ctx(None), soon())
        .unwrap();
}

#[test]
fn asset_from_theme_folders() {
    let fam = tempfile::tempdir().unwrap();
    let variant = fam.path().join("latte");
    std::fs::create_dir_all(&variant).unwrap();
    std::fs::write(variant.join("nvim.lua"), "v").unwrap();
    std::fs::write(fam.path().join("eza.yml"), "f").unwrap();
    let dir = plugin(
        "a",
        "import { asset, fs } from 'themectl';
         export function supports() {
           const v = fs.read(asset('nvim.lua', { from: 'theme' }));
           const f = fs.read(asset('eza.yml', { from: 'theme' }));
           let missing = false;
           try { asset('x.toml', { from: 'theme' }); } catch (e) { missing = String(e).includes('x.toml') && String(e).includes('catppuccin:latte'); }
           return v === 'v' && f === 'f' && missing;
         }
         export function apply() {}",
        &[],
    );
    let env = Env {
        assets: PathBuf::new(),
        theme_dirs: vec![variant, fam.path().to_path_buf()],
        theme_id: "catppuccin:latte".into(),
    };
    let path = std::path::absolute(dir.path()).unwrap();
    let mut hooks = JsHooks::load(&path, "a", &env, soon()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}

#[test]
fn ctx_theme_has_id_and_appearance_only() {
    let dir = plugin(
        "a",
        "export function supports(ctx) {
           const keys = Object.keys(ctx.theme).sort().join(',');
           return keys === 'appearance,id' && ctx.theme.id === 'test:dark';
         }
         export function apply() {}",
        &[],
    );
    let path = std::path::absolute(dir.path()).unwrap();
    let mut hooks = JsHooks::load(&path, "a", &Env::default(), soon()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}

#[test]
fn asset_from_a_theme_without_variants() {
    let theme = tempfile::tempdir().unwrap();
    std::fs::write(theme.path().join("nvim.lua"), "t").unwrap();
    let dir = plugin(
        "a",
        "import { asset, fs } from 'themectl';
         export function supports() {
           return fs.read(asset('nvim.lua', { from: 'theme' })) === 't';
         }
         export function apply() {}",
        &[],
    );
    let env = Env {
        assets: PathBuf::new(),
        theme_dirs: vec![theme.path().to_path_buf()],
        theme_id: "everforest".into(),
    };
    let path = std::path::absolute(dir.path()).unwrap();
    let mut hooks = JsHooks::load(&path, "a", &env, soon()).unwrap();
    assert_eq!(hooks.supports(&test_ctx(None), soon()).unwrap(), Some(true));
}
