# Proposal

## Why

Every theme must be `family/variant`, so a theme with one look still needs
`[defaults]` plus an invented variant (`everforest/dark-hard`,
`rose-pine/default`). Wallpapers come from three places, and
`wallpaper_sources` makes installed themes depend on folders that exist
only on one machine or in other theme repos. themectl is in alpha, so this
is the moment to simplify the theme format once, with breaking changes.

## What Changes

- **BREAKING** The top level of `theme.toml` is the theme. `[variants.<v>]`
  is optional: without it the folder is one theme; with it the top level
  holds the shared values and each variant is one theme. `[defaults]` is
  removed; a file that has it fails with a message to move its keys to the
  top level.
- **BREAKING** Theme ids are `name` for a theme without variants and
  `name:variant` for a variant, parsed in one place. `name/variant` no
  longer resolves, also in `[schedule]` and `state.toml`.
- `random` is no longer allowed as a theme name.
- **BREAKING** `wallpaper_sources` and `shared_wallpapers/` are removed.
  Wallpapers come only from the variant's `wallpaper/` folder and the
  theme's `wallpaper/` folder, so every theme repo is self-contained.
- **BREAKING** `ctx.theme` is `{ id, appearance }`; `family` and `variant`
  are removed. The plugin `api` stays `1`.
- **BREAKING** `themectl list --json` prints `{ id, appearance, current }`.
- User-facing text says "theme" and "variant"; the word "family" goes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-store`: theme folders, the file format without `[defaults]`,
  theme ids with `:`, themes without variants, the reserved name `random`,
  and errors that name the right id.
- `wallpaper-selection`: candidates come only from the variant and theme
  `wallpaper/` folders.
- `theme-cli`: `list --json` shape, ids in examples, doctor wording.
- `theme-schedule`: slot themes use the new id form.
- `plugin-lifecycle`: `ctx.theme` is `{ id, appearance }`.
- `plugin-api`: `asset(..., { from: "theme" })` looks in the variant
  folder, then the theme folder; a theme without variants has only its
  folder.
- `plugin-manifest`: `wallpaper_sources` is no longer a reserved name.
- `package-install`: a theme repo needs at least one theme that resolves;
  install output and name checks use the new ids and terms.
- `config-layout`: the config root has no `shared_wallpapers/`; the theme
  schema describes the new format; example ids.
- `user-facing-copy`: the term list says theme and variant, not family.

## Impact

- Code: `src/core/store.rs`, `wallpaper.rs`, `schedule.rs`, `schema.rs`,
  `apply.rs`, `install.rs`, `dirs.rs`, `src/cli/theme.rs`, `install.rs`,
  `doctor.rs`, `src/main.rs` help text, `src/plugin/target.rs`,
  `manifest.rs`, `api/mod.rs`, `themectl.d.ts`.
- Tests and fixtures across `src/` and `tests/`; insta snapshots;
  `schemas/theme.schema.json`.
- Docs: `README.md`, `docs/themes.md`, `docs/plugins.md`, `AGENTS.md`.
- Outside this repo, as follow-up work: the 8 theme repos (drop
  `[defaults]` and `wallpaper_sources`, copy borrowed wallpapers,
  everforest becomes standalone), and the Raycast and dango integrations,
  which read `family` and `variant` from `list --json`.
- Users must rewrite ids in `[schedule]` and run `themectl set` once,
  because the saved current id no longer resolves.
- No new dependencies. Nothing is platform-specific.
