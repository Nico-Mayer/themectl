# Design

## Context

`src/plugin/` already has the manifest, `run_all`, the JS host and the
API; only tests call it. `src/main.rs` has one command, `plugin check`.
Decisions are in `AGENTS.md` under "Decided: core"; the specs hold the
requirements. The Go version on `main` is the reference for behavior that
carries over (store, merge, wallpaper, list output).

## Goals / Non-Goals

**Goals:**
- `themectl set <id>` works end to end on all three OSes.
- Small, testable pieces with no global state: every path comes from one
  `Dirs` value, so tests point it at temp folders.

**Non-Goals:**
- Cloning or updating themes and plugins (step 7). Until then, plugins
  are found as folders in `<data>/plugins/`.
- Validating plugin sections at runtime; editors use the generated schema.
- Color in the output.

## Decisions

### Module layout

```
src/core/
  dirs.rs       Dirs { config, data, cache } from env overrides or defaults
  settings.rs   themectl.toml: enable list, per-target tables
  state.rs      state.toml read and atomic write
  store.rs      families in both theme folders, parse, merge, list, random
  palette.rs    required check, derived colors, appearance warning
  wallpaper.rs  candidate folders, subfolder filter, pick
  schema.rs     theme and settings schema from core parts + plugin schemas
  apply.rs      one place that builds Input per target and calls run_all
src/builtin/
  mod.rs        targets(): both builtins as Box<dyn Target>
  appearance.rs macOS osascript, Windows registry + broadcast
  wallpaper.rs  macOS osascript, Windows SystemParametersInfoW
src/cli/        one file per command, plus output.rs for result lines
```

### Paths

`Dirs::detect()` reads `THEMECTL_CONFIG_DIR`, `THEMECTL_DATA_DIR` and
`THEMECTL_CACHE_DIR`, else uses `~/.config/themectl`, etcetera's
`data_dir()/themectl` on macOS and Linux, `%LOCALAPPDATA%\themectl` on
Windows, and etcetera's `cache_dir()/themectl`. The asset cache is
`<cache>/assets`; `cache clear` removes only that folder, which matters on
Windows where cache and data share `%LOCALAPPDATA%\themectl`. The plugin
API's asset cache moves to the same `<cache>/assets` through `State`.

### Theme parsing

`theme.toml` is read into `toml::Table`, not typed structs, because
sections belong to plugins. Merge works on `toml::Value`: per top-level
key the variant wins; for tables (sections), per key, with arrays and
nested tables replaced. Core keys are then pulled out: `appearance`
(enum), `wallpaper_sources` (`Vec<String>`), `palette` (validated). The
rest becomes `sections: BTreeMap<String, serde_json::Value>`, converted
once for `ctx.section`.

Alternative: typed structs per section as in Go. Rejected: the core no
longer knows any app.

### Palette

`palette.rs` reuses `plugin::api::color` for `mix` and `luminance`.
Required keys are a const list; unknown keys warn so typos like
`bright_whte` surface without breaking themes made for newer cores. The
appearance check uses a luminance threshold of 0.18, about the perceptual
midpoint. Derived colors use the formulas in the spec;
`accent_foreground` compares WCAG contrast ratios.

### Applying

`apply::run(theme, wallpaper, dirs, settings)` builds the target list
(builtins first, then plugins from `<data>/plugins/*` sorted by name), the
enable list from settings, and an `Input` per target: `ctx` with the
target's section, palette, settings table without `palette`, wallpaper and
platform, plus `palette_never` and the theme folders for
`asset(..., { from: "theme" })`. It writes the generated files first,
then calls `run_all`, then saves the state, then returns outcomes for the
CLI to print. `set`, `refresh` and `wallpaper set` all go through it.

### Theme folders in the plugin API

`Input` gains `theme_dirs: Vec<PathBuf>` (variant folder, family
folder). `JsPlugin::load` stores them in `State`; `asset(src, { from:
"theme" })` checks them in order with the same escape rule as plugin
paths. The JS shim passes `options.from === "theme"` as a bool.

### Builtins

Both implement `Target` + `Hooks` directly in Rust with
`platforms = [macos, windows]`. On Linux they compile but are filtered out
by `run_all`, so no `cfg` gaps in the target list. Each reads the current
value first and writes only when it differs, so repeated `set` runs (the
schedule) stay fast and report unchanged. `reset` does nothing.
- Reading: macOS `get dark mode` and `get picture of desktop 1`; Windows
  the registry value and `SPI_GETDESKWALLPAPER`.
- macOS: `osascript` through `plugin::api::exec::exec` with the hook
  deadline (`tell application "System Events" to tell appearance
  preferences to set dark mode to …`; `tell every desktop to set picture
  to …`).
- Windows: `windows-sys` for `RegSetKeyValueW`, `SendMessageTimeoutW`
  (`WM_SETTINGCHANGE` with `ImmersiveColorSet`, as Go did) and
  `SystemParametersInfoW(SPI_SETDESKWALLPAPER, …, SPIF_UPDATEINIFILE |
  SPIF_SENDCHANGE)`. Alternative: PowerShell. Rejected: slow start and
  quoting issues.

Builtin calls change the user's desktop, so tests cover them only through
small pure functions (script text, registry values); CLI tests always set
an enable list without builtins.

### Outcomes for settings

`Hooks::apply` returns `Vec<String>` of what changed instead of
`Vec<PathBuf>`: file paths for plugins, `dark mode` or the wallpaper path
for builtins. `Outcome::Applied { changed }` follows. An empty list stays
`Unchanged`, as the plugin-lifecycle spec says.

### Doctor

`target.rs` gains `diagnose(targets, opts, input_for)`: the same filters
as `run_all`, then `load`, `supports` (with the palette switch) and
`check` per target, never `apply` or `reset`. It returns the result per
target for `doctor`.

### Wallpaper selection

`wallpaper::candidates(theme, dirs)` returns a sorted list; `pick` uses
`fastrand` and skips the state's current wallpaper when another exists.
An entry with a slash is a theme id, looked up in both theme folders (own
first); a plain name is `shared_wallpapers/<name>`, like Go. `.heic` is
only a candidate on macOS. `wallpaper set <file>` stores the absolute
path.

### Schemas

`schema.rs` builds JSON with `serde_json::json!`: core properties plus one
property per plugin whose value is that plugin's schema file (or `{}`),
for `defaults` and `variants.*`. Hand-built JSON replaces `schemars` from
the crate list: the schema is assembled from plugin files at runtime, so
derive macros do not help. A snapshot test catches drift.

### CLI output

`output.rs` prints one line per outcome: `ghostty  updated`,
`nvim  skipped: theme has no nvim section`, `zed  failed: <error>`, with
what changed under `-v`. No color in this change. `--json` outputs use
`serde_json` structs. Every picker uses `demand::Select` only when stdin
and stdout are terminals, else fails with a hint.

### State

`state.toml`: `theme = "family/variant"`, `wallpaper = "<path>"`. Written
with `plugin::api::fs::write_atomic` after `run_all`, also on partial
failure, because the theme was applied to the targets that worked.

## Risks / Trade-offs

- [Go users' themes have no palette] -> clear error naming the missing
  colors; README migration note.
- [Tests touching the real desktop] -> builtins never in test enable
  lists; only their pure parts are unit-tested; manual check on macOS and
  Windows listed in tasks.
- [`osascript` wallpaper on many Spaces only sets the current Space] ->
  accepted, same as Go.
- [macOS asks for permission to control System Events, and a background
  run (schedule) may be denied] -> the builtin fails with the osascript
  message; README explains the permission.
- [The family name rule may reject existing Go family folders] -> the
  README migration note says to rename them.
- [`demand` on Windows terminals] -> picker only when both streams are
  terminals; otherwise a clear error.
- [Two theme folders confuse users] -> `doctor` shows both paths and the
  duplicates.

## Open Questions

- Exact `windows-sys` feature list; settled when the code compiles.
