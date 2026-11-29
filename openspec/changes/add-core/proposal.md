# Proposal

## Why

The plugin host exists, but nothing feeds it real themes yet. The core
turns `themectl set catppuccin/latte` into a resolved theme, a full
palette, a chosen wallpaper and one run of every enabled plugin and
builtin, so the Rust version becomes usable end to end.

## What Changes

- Theme store: theme families in the own `themes/` (config root) and the
  cloned `themes/` (data folder); `theme.toml` with `[defaults]` and
  `[variants.<v>]`, merged per top-level key; `appearance` and a palette
  required.
- Palette: required colors are checked, optional colors are derived, and
  a warning appears when the background does not fit `appearance`.
- Wallpaper selection from the variant folder, the family folder and
  `wallpaper_sources`, with `light/` and `dark/` subfolders.
- Settings in `themectl.toml`: `plugins = [...]` and `[<plugin>]` tables.
  The core writes `schemas/theme.schema.json`,
  `schemas/settings.schema.json` and `themectl.d.ts`.
- Per-machine state file in the data folder: current theme and wallpaper.
- Builtins `system-appearance` and `wallpaper` for macOS and Windows.
- `asset(src, { from: "theme" })` resolves files from the theme folders.
- CLI: `list`, `set` (with `random`), `current`, `refresh`, `wallpaper`,
  `doctor`, `cache clear`, `completions`.
- **BREAKING** for Go users: themes need a `[palette]`, and app sections
  only work with a matching plugin.

Out of scope: `install`, `uninstall`, `update`, `sync`, `plugin add`
(step 7); `auto` and `schedule` (step 8); runtime validation of plugin
sections against their schemas (editors validate through the generated
schema).

## Capabilities

### New Capabilities

- `config-layout`: config root, data folder, state file, `themectl.toml`
  and the generated schema and type files.
- `theme-store`: theme families, parsing, variant merge, palette rules,
  listing and random choice.
- `wallpaper-selection`: wallpaper candidates and the random pick.
- `system-builtins`: the `system-appearance` and `wallpaper` builtins.
- `theme-cli`: the user commands of the core and their output.

### Modified Capabilities

- `plugin-api`: `asset` gains `{ from: "theme" }`.

## Impact

- New code under `src/core/` (store, palette, wallpaper, settings, state),
  `src/builtin/` and `src/cli/`.
- New crates: `clap_complete`, `demand`, `fastrand` (random pick) and
  `windows-sys` (Windows only, for registry, wallpaper and broadcast).
- `run_all` gets its first real caller; `Input` gains the theme folders;
  `Hooks::apply` reports what changed as strings so builtins can report
  settings; `target.rs` gains a check-only `diagnose` for `doctor`.
- macOS and Windows behavior differs for the builtins; Linux has none.
