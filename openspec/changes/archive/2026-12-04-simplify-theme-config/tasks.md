# Tasks

## 1. Theme file and ids

- [x] 1.1 In `src/core/store.rs`, read the top level as the base table and split off `variants`; fail with the migration message when `defaults` is present; a file without `variants` yields one theme with id `<name>`, variants yield `<name>:<variant>`; an empty `[variants]` table yields no theme and a warning. Replace `family`, `variant`, `family_dir` and `wallpaper_sources` on `Theme` with `dir` and `variant_dir: Option<PathBuf>` as in `design.md`. Rewrite the `catppuccin()` fixture to the new format and add an `everforest()` fixture without variants. Verify with store unit tests: theme without variants resolves, empty variant inherits the top level, section and palette merge, `[defaults]` fails with the message, empty `[variants]` lists nothing and warns, `list` holds both id forms sorted; accept the `resolved_theme_snapshot` with `cargo insta review`
- [x] 1.2 Add `parse_id` in `src/core/store.rs` (split at the first `:`, both parts valid names) and use it in `Store::resolve` with the errors from the `theme-store` spec: old `/` form, bare name of a theme with variants (lists its ids), `name:x` for a theme without variants (suggests `name`). Verify with unit tests for each case and for `a:b:c` and `a:` being rejected
- [x] 1.3 Reject the theme name `random`: skip such a folder with a warning in discovery and refuse it in install (`src/core/install.rs`), keeping `valid_name` as the character rule. Verify with a store test (`themes/random/` not listed, warning shown) and an install test (repo named `random` refused, message suggests `--name`)
- [x] 1.4 Update `resolvable_variants` and install (`src/core/install.rs`, `src/cli/install.rs`): a repo needs at least one theme that resolves, an old-format repo is refused with the migration message, the output suggests `themectl set <first id>`, and "family" leaves the messages. Replace the uninstall current-theme check (`src/cli/install.rs:107`, `split('/')`) with `parse_id`. Verify in `src/core/install_tests.rs` and `tests/install_cli.rs` for a repo with variants (`nord:dark`), one without (`set <name>`) and one with `[defaults]`, and that the existing "current theme is gone" assertion in `tests/install_cli.rs` passes with a `:` id
- [x] 1.5 Update `tests/core_cli.rs` ids to the `:` form, and add cases that `set catppuccin/latte` fails naming the id and suggesting `themectl list`, that `list --json` entries are `{ id, appearance, current }` only (`src/cli/theme.rs` `ListEntry`), and that `doctor` reports a `state.toml` with `catppuccin/latte` as a current theme that does not load. Verify with `cargo test` and `cargo insta review` for changed snapshots
- [x] 1.6 Rewrite `docs/themes.md` for the new format (top level, optional `[variants]`, ids, no `[defaults]`) with one example of each kind, and update `README.md` ids, the intro sentence, the `list --json` shape and the migration notes, including: rewrite `[schedule]` ids, run `themectl set` once, and upgrade themectl on every machine before `themectl update` or `sync`, because `themectl.lock` is shared through dotfiles. Verify `rg -n -i "famil|\[defaults|[a-z]/(latte|mocha|night|day|storm|dark|light|polar)\b" docs/themes.md README.md` finds no old ids or terms

## 2. Schedule ids

- [x] 2.1 In `src/core/schedule.rs`, validate slot ids with `parse_id`; an old `/` id stops with a message naming the key and the `name` or `name:variant` form; `random` stays allowed only as the whole value, not as a list item. Change the settings schema regex in `src/core/schema.rs` as in `design.md`. Verify with unit tests: `nord:night`, `everforest` and `nord` accepted (move `nord` out of the existing rejected cases), `random` accepted as a value, `["random"]` rejected, `nord/night` failing with the key; update `tests/schedule_cli.rs` ids and accept the settings schema snapshot with `cargo insta review`
- [x] 2.2 Update the Schedule section of `README.md` to the new ids and verify the example `[schedule]` loads with `themectl schedule status` against a debug build

## 3. Wallpapers

- [x] 3.1 In `src/core/wallpaper.rs`, drop the `Dirs` and `Store` arguments of `candidates` and use only the variant `wallpaper/` (whole) and the theme `wallpaper/` (top level plus the appearance subfolder); update the callers in `src/cli/theme.rs`; delete `Dirs::shared_wallpapers` and `Store::family_dir`, which have no other callers. Verify with unit tests: variant plus theme folder, theme without variants, light variant skips `dark/`, an old `wallpaper_sources` adds nothing and warns as an unknown setting
- [x] 3.2 Remove `wallpaper_sources` and `shared_wallpapers/` from `docs/themes.md`, `docs/plugins.md` (reserved names line) and `README.md` (layout table, migration notes except the line that says they were removed, keep-in-dotfiles line). Verify `rg -n "wallpaper_sources|shared_wallpapers" README.md docs src/main.rs src/cli` finds nothing outside the migration sections of `README.md` and `docs/themes.md`

## 4. Plugin context and schema

- [x] 4.1 Change `ThemeInfo` in `src/plugin/target.rs` to `{ id, appearance }` and fill it in `src/core/apply.rs`; build `theme_dirs` from `[variant_dir, dir]`. Keep `Env.theme_id`; only its value changes. Update `src/plugin/themectl.d.ts` to `theme: { id: string; appearance: "light" | "dark" }`. Verify with a host test that `ctx.theme` has `id` and `appearance` and no `family`, an asset test for a theme without variants, and the d.ts test still passing
- [x] 4.2 Remove `wallpaper_sources` from the reserved names in `src/plugin/manifest.rs`, keeping `defaults` and `variants`. Verify with a manifest test that `defaults` is still rejected as reserved
- [x] 4.3 Change `theme_schema` in `src/core/schema.rs` to the base table plus `variants`, without `wallpaper_sources` and `defaults`; regenerate with `THEMECTL_UPDATE_SCHEMA=1 cargo test`. Verify the schema tests (plugin section under the top level and under `variants.<v>`), accept the theme schema snapshot with `cargo insta review`, and check that `schemas/theme.schema.json` matches
- [x] 4.4 Update `docs/plugins.md` for `ctx.theme` and for `asset(..., { from: "theme" })` (variant folder, then theme folder). Verify `rg -n -i "famil|ctx.theme.variant" docs/plugins.md` finds nothing

## 5. Copy and project notes

- [x] 5.1 Replace "family" in user-facing text: help in `src/main.rs` (`set`, `install --name`, `uninstall`), `src/cli/theme.rs` (empty list hint), `src/cli/doctor.rs` (duplicate warning), store and install messages. Rename the `doctor --json` key `duplicate_families` to `duplicate_themes` and update `tests/core_cli.rs`. Verify `rg -n -i "famil" src tests` finds nothing, and the CLI tests pass
- [x] 5.2 Update `AGENTS.md`: the intro (`name` or `name:variant`), the Ecosystem line about theme repos, and drop "theme family repos". Verify by reading the changed lines
- [x] 5.3 Run `mise run check` and verify it passes; CI covers macOS, Linux and Windows

## Workflow follow-up

- Review the code with the `subagent-code-review` skill and fix its findings.
- Mark the breaking commits with `!` and a `BREAKING CHANGE:` footer.
- After release: update the 8 theme repos, and the Raycast and dango integrations, as listed in `design.md` - Migration Plan.
