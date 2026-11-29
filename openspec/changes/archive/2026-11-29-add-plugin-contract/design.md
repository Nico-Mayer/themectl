# Design

## Context

The branch has only a hello-world `main.rs`. Theme parsing, settings and the
`set` command arrive with the core change, so this change builds the plugin
side against a plain `Ctx` value that tests fill from fixtures. Decisions
behind this change are recorded in `AGENTS.md` under "Rewrite plan"; the
specs hold the requirements.

## Goals / Non-Goals

**Goals:**
- A host that loads a plugin directory, runs its hooks and returns one
  outcome per plugin, usable by the core and by `plugin check`.
- One Rust trait that both JS plugins and builtins implement.
- An API small enough to keep stable under `api = 1`.

**Non-Goals:**
- Reading themes or settings from disk, or printing the final summary of
  `set` (core change).
- Sandboxing plugins.

## Decisions

### Module layout

```
src/plugin/
  manifest.rs   plugin.toml parsing and validation
  target.rs     Target and Hooks traits, Ctx, Outcome, run_all()
  host.rs       JsPlugin: rquickjs runtime, loader, hook calls, timeout
  api/          themectl module: paths, fs, edit, exec, asset, color, log
  themectl.d.ts embedded with include_str!
src/cli/plugin.rs  `plugin check`
```

### `Target` and `Hooks`

`Target` (`Send + Sync`) holds what is known before loading: `name`,
`platforms`, `palette` and `load(&self, deadline) -> Result<Box<dyn
Hooks>>`. `Hooks` has `supports`, `check`, `apply` and `reset`. `load` is
called inside the worker thread, so a `JsPlugin` builds its rquickjs
runtime there and the runtime never crosses threads. Builtins (later)
return themselves from `load`. `run_all(targets, ctx_for)` applies the
platform filter, the palette switch, then the hook order from the spec,
and returns `Vec<Outcome>`: `Applied { changed }`, `Unchanged`, `Skipped {
reason }` or `Failed { error }`. A load error becomes `Failed`.
Alternative: a separate builtin path in the core. Rejected because the
shared contract is a goal. Alternative: one trait with hook methods.
Rejected: a JS plugin would have to keep a non-`Send` runtime between
calls.

### Threads and runtimes

`run_all` uses `std::thread::scope` with one thread per target. Each JS
thread creates its own `rquickjs::Runtime` and `Context` (rquickjs 0.15,
features `loader` and `macro`), so the `parallel` feature is not needed;
without it `Runtime` is not `Send`, which the `load` split handles.
Alternative: one runtime with several contexts. Rejected: one runtime is
single-threaded, so plugins would run one after another.

### Timeouts

One deadline per hook (30 s), and one for module evaluation.
`Runtime::set_interrupt_handler` stops JS past the deadline. Native calls
cannot be interrupted, so `exec` and `asset` use `min(requested,
remaining)` as their own timeout. That keeps the 30 s limit real.

### Module loading

A resolver allows `themectl` (built-in module) and relative specifiers that
stay inside the plugin directory after normalizing `..`. Everything else
fails to resolve. Modules are ES modules; `index.js` exports hooks by name.

### Load-time guard

A per-runtime flag `in_hook` is false during module evaluation. Functions
in `fs`, `edit`, `exec` and `asset` throw while it is false. `paths`,
`which`, `color` and `log` stay usable so plugins can compute constants at
the top level; `which` only reads `PATH`. This keeps `plugin check` free of
side effects even though it evaluates `index.js`.

### Logging

`log.*` maps to `tracing` events with a `plugin` field. `main` installs a
`tracing-subscriber` fmt subscriber; `warn` shows by default, `info` and
`debug` with `-v`.

### Change tracking

Each hook keeps a map from path to the content it had when the hook first
touched it (`fs.write`, `fs.remove`, `edit.*`). At hook end, paths whose
content differs are `changed`; an empty list becomes `Unchanged`. Comparing
start and end, not each write, keeps a run without net changes
"unchanged". This also prepares `set --dry-run`: the same functions can
record instead of write.

### Config edits

`edit.toml` uses `toml_edit::DocumentMut`; `edit.jsonc` uses the
`jsonc-parser` CST. Both walk the object: plain objects descend into or
create tables, `edit.replace(obj)` (a tagged wrapper object) replaces the
table whole, `null` removes, other values replace. The edited document is
written once. Before writing, line endings are normalized to the ones the
file had, since both libraries insert `\n`. This replaces the "nested keys
as arrays" wording in `AGENTS.md`; `edit.replace` covers theme tables that
must not keep keys from the previous theme.

### Atomic writes

Resolve the target with `std::fs::canonicalize` when it exists, so a
symlink (dotfiles, stow) stays a symlink and its real file is updated.
Write a temp file next to the real file, copy the old file's permissions,
then rename over it. On Windows `std::fs::rename` replaces an existing
file.

### Finding programs

The `which` crate resolves programs, including `PATHEXT` on Windows.
`exec` runs the resolved path, so `code.cmd` works; Rust's `Command`
quotes arguments for `.cmd` and `.bat` safely. Alternative: own `PATH`
walk. Rejected: the crate already handles the platform rules.

### Paths

`etcetera::choose_base_strategy`: XDG on macOS and Linux, Known Folders
on Windows. Many macOS apps read `~/.config`, so XDG fits there too.
`expand` handles `~`, `$VAR`, `${VAR}` and, on Windows, `%VAR%`.

### Assets

Cache at `<paths.cache>/themectl/assets/<sha256 of url><ext>`. `sha2` gives
a stable key across Rust versions, which std hashers do not promise. Download to a
temp file and rename, so a failed download leaves no cache entry. Cached
files never expire; a changed URL is a new entry.

### Colors

Parse `#rrggbb` and `#rrggbbaa`. `mix` interpolates sRGB channels.
`lighten` and `darken` change HSL lightness by `amount` (0 to 1).
`luminance` is WCAG relative luminance. Output keeps alpha only when it is
not fully opaque.

### Settings and the palette switch

`ctx.settings` is the user's `[<plugin-name>]` table from `themectl.toml`
without the core key `palette`, which holds `"fallback"` or `"never"`. The
core change reads the file; this change only defines the shape.

### `themectl.d.ts` drift test

The API registers functions from one table of names. A test parses the
`.d.ts` for `function` and property names under `declare module
"themectl"` and compares both sets. Alternative: generate the file from
Rust. Rejected for now: hand-written types read better for plugin authors.

## Risks / Trade-offs

- [rquickjs API changes between minor versions] -> pin `0.15` and keep all
  rquickjs use inside `host.rs` and `api/`.
- [A native call ignores the hook limit] -> `exec` and `asset` cap their
  timeout at the time left in the hook.
- [Plugins run untrusted code with full user rights] -> accepted; install
  shows a trust warning (plugin install change).
- [`canonicalize` on Windows returns `\\?\` paths] -> use it only to find
  the real file; report the path the plugin passed.
- [Output, exit codes and the `.d.ts` write on every run need a command]
  -> this change delivers them as `run_all` outcomes and functions; the
  core change wires them to `set` and tests them there.
