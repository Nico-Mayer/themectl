# Tasks

## 1. Setup

- [x] 1.1 Change `Hooks::apply` and `Outcome::Applied` to `Vec<String>` of what changed; verify existing plugin tests still pass
- [x] 1.2 Add `clap_complete`, `demand`, `fastrand` and `windows-sys` (Windows only) to `Cargo.toml` and create the `src/core/` and `src/builtin/` modules from design.md; verify `mise run check` passes

## 2. Paths, settings and state

- [x] 2.1 `Dirs` with defaults and `THEMECTL_CONFIG_DIR`, `THEMECTL_DATA_DIR`, `THEMECTL_CACHE_DIR` overrides; verify with unit tests for overrides and a cfg-gated Windows test for `%LOCALAPPDATA%\themectl`
- [x] 2.2 Parse `themectl.toml`: optional file, `plugins` list, per-target tables, `palette` switch validation; verify with tests for each config-layout settings scenario
- [x] 2.3 Read and write `state.toml` atomically; verify with tempfile tests for missing, written and reread state
- [x] 2.4 Move the plugin asset cache to `<cache>/assets` via `State`; verify the existing asset tests and a test that `cache clear` leaves a sibling data folder intact

## 3. Theme store and palette

- [x] 3.1 Find families in both theme folders (own wins), name pattern, skip folders without `theme.toml`; verify with tempfile tests
- [x] 3.2 Parse `theme.toml`, merge variants per the spec, extract `appearance`, `wallpaper_sources`, `palette` and sections; verify with tests for each variant-merge and appearance scenario and an `insta` snapshot of a resolved theme
- [x] 3.3 Palette check, derived colors and appearance warning; verify with tests for missing, invalid and unknown keys, each derived color, kept own values and the warning
- [x] 3.4 List (sorted, appearance filter, broken variants warned) and random pick avoiding the current theme; verify with tests including "nothing matches"

## 4. Wallpaper selection

- [x] 4.1 Candidates from variant, family, theme-id sources (with a slash) and `shared_wallpapers/` (plain names), with `light/`/`dark/` filtering and image extensions (`.heic` only on macOS); verify with tempfile tests for each wallpaper-selection scenario
- [x] 4.2 Random pick that avoids the current wallpaper and yields null without candidates; verify with unit tests

## 5. Plugin API: theme files

- [x] 5.1 Add `theme_dirs` to `Input` and `State`, `asset(src, { from: "theme" })` with variant-then-family lookup and escape check, update the JS shim and `themectl.d.ts`; verify with host fixture tests for the three new plugin-api scenarios and the drift test

## 6. Builtins

- [ ] 6.1 `system-appearance` target: read current mode, write only when different, macOS `osascript`, Windows registry values and broadcast, `reset` does nothing; verify script text, registry values and the unchanged decision with unit tests, then manually on macOS and Windows
- [ ] 6.2 `wallpaper` target: supported only with `ctx.wallpaper`, read current picture, set only when different, macOS `osascript`, Windows `SystemParametersInfoW`, outcome names the file, `reset` does nothing; verify supports and unchanged logic with unit tests, then manually on macOS and Windows
- [x] 6.3 Verify both builtins are silent on Linux with a `run_all` test filtered by platform

## 7. Applying and generated files

- [x] 7.1 Build schemas from core parts and plugin schema files and write them with `themectl.d.ts` when changed; verify with an `insta` snapshot and an unchanged-files test
- [x] 7.2 `apply::run`: targets (builtins, then `<data>/plugins/*`), enable list with unknown-name warning, per-target `Input`, generated files, `run_all`, state save on partial failure; verify with an integration test using the example plugin in temp dirs

## 8. CLI

- [x] 8.1 Result line output without color, with words for every outcome and `-v` change lists; verify with `insta` snapshots and review against `openspec/specs/user-facing-copy/spec.md`
- [x] 8.2 `list`, `current` with `--json`; verify with `assert_cmd` tests in temp dirs, including "nothing set"
- [x] 8.3 `set <id>`, `set random --light/--dark`, pickers only when stdin and stdout are terminals; verify with `assert_cmd` tests for success, unknown id, partial failure exit code and no-terminal error
- [x] 8.4 `refresh` and `wallpaper` (`set <file>` stored as absolute path, `set --random`, `list`, picker); verify with `assert_cmd` tests that refresh keeps the wallpaper, `wallpaper set` records the absolute path, and the picker fails without a terminal
- [x] 8.5 `diagnose` in `target.rs` (supports and check only), `doctor` with `--json`, `cache clear`, `completions <shell>`; verify with a test that `diagnose` never calls `apply` or `reset`, and `assert_cmd` tests for an unhealthy plugin, duplicate families, cache removal and a fish script

## 9. Docs

- [x] 9.1 Update `README.md`: commands, config root and data folder, `THEMECTL_*` overrides, theme format with `[palette]`, wallpaper folders, macOS automation permission, migration notes for Go users (add a palette, family name rule); verify every command shown runs in a temp setup
- [x] 9.2 Update `docs/plugins.md` for `asset(src, { from: "theme" })` and where plugins live until `themectl sync` exists; verify the example plugin still passes `themectl plugin check`

## 10. Integration

- [x] 10.1 Run `mise run check` locally and on the CI matrix; verify all three jobs pass on the PR
