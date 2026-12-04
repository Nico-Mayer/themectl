# Design

## Context

See `proposal.md` for the motivation and the delta specs for the rules.
State today that the design builds on:

- `src/core/store.rs`: `read_family` splits `theme.toml` into `defaults`
  and `variants`; `resolve` merges them with `merge` and builds a `Theme`
  with `id`, `family`, `variant`, `wallpaper_sources` and `family_dir`.
  `Store::resolve` and `resolvable_variants` split ids at `/`.
- Ids are also split in `src/core/schedule.rs` (`is_id`),
  `src/core/wallpaper.rs` (sources) and checked by a regex in the settings
  schema (`src/core/schema.rs`).
- `src/core/wallpaper.rs::candidates` takes the `Store` and `Dirs` only to
  resolve `wallpaper_sources`; `Dirs::shared_wallpapers` exists only for
  it.
- `src/core/apply.rs` builds `ThemeInfo { family, variant, appearance }`
  for `ctx.theme`, `theme_dirs` for `asset`, and `Env.theme_id` for asset
  error messages.
- `themectl.d.ts` is embedded and checked against the JS API by a test.
- `schemas/theme.schema.json` is checked against the generated schema by a
  test.

## Goals / Non-Goals

**Goals:**

- One function parses ids; every other place calls it or compares whole
  id strings.
- The theme file stays one TOML table with one merge rule.

**Non-Goals:**

- No reading of the old format, no automatic rewrite of `theme.toml`,
  `[schedule]` or `state.toml`.
- No `default` variant, no shorthand `catppuccin` for one of its variants.
- No change to the palette, derived colors or plugin sections.
- No edits to the theme repos or the integrations; they follow in their
  own repos after this ships.

## Decisions

### The top level is the base table, `variants` is split off

`read_theme` (renamed from `read_family`) parses the file, removes
`variants`, and keeps the rest as the base table. If the base table has a
`defaults` key, it fails with the migration message. A file without
`variants` yields one theme from the base table; a file with variants
yields one theme per variant from `merge(base, variant)`, as today.

Alternative: keep `[defaults]` and only allow a file without variants.
Rejected: two places for shared values and a nesting level every file
pays for.

An empty `[variants]` table (no entries) counts as a theme with variants
and none declared, so it resolves nothing, `list` warns, and install
refuses it. This avoids a file whose meaning flips when its last variant
is removed.

### `Theme` loses `family`, `variant` and `wallpaper_sources`

`Theme` keeps `id`, `appearance`, `palette`, `sections` and two folders:
`dir` (the theme folder) and `variant_dir: Option<PathBuf>`. Asset lookup
and wallpaper candidates use `[variant_dir, dir]` with `None` skipped.
`list` and `ctx.theme` need only `id` and `appearance`, so nothing else
reads the parts.

### One id parser in the store

`store::parse_id(&str) -> Option<(&str, Option<&str>)>` splits at the
first `:` and checks each part with `valid_name`; a second `:` or an empty
part is `None`. `Store::resolve`, `schedule` validation and the uninstall
warning use it. Error messages for the two wrong-shape cases (bare name of
a theme with variants, `name:x` for a theme without) come from
`Store::resolve`, which has the file in hand.

The settings schema regex becomes
`^[a-z0-9][a-z0-9._-]*(:[a-z0-9][a-z0-9._-]*)?$` for single ids (it also
matches `random`) and the same with a `(?!random$)` lookahead for list
items.

Alternative: ids as opaque strings matched against a list of all ids.
Rejected: it needs every theme file read for one lookup and gives worse
errors.

`:` is not valid in Windows file names; ids are never used as paths
(state, schedule and messages only), so this is safe on all three OSes.

### `random` is rejected where names enter

`valid_name` stays the character rule for theme and variant names. A
separate check rejects the theme name `random` in folder discovery (skip
with a warning, like invalid names) and in install. A variant may be
called `random`, because `x:random` cannot clash with `set random`.

### Wallpapers come from the theme only

`wallpaper::candidates(theme)` loses its `Dirs` and `Store` arguments:
the variant folder's `wallpaper/` whole, then the theme folder's
`wallpaper/` top level plus `light/` or `dark/`. `Dirs::shared_wallpapers`
and `Store::family_dir` lose their only callers and are deleted. An old `wallpaper_sources` array is a non-table top-level key
and already gets the "not a known setting" warning.

### `ctx.theme` is `{ id, appearance }`

`ThemeInfo` becomes `{ id, appearance }`. `Env.theme_id` stays: it
reaches the JS state at load time for asset errors, and it already holds
`theme.id`, so only its value changes. `themectl.d.ts` changes to
`theme: { id: string; appearance: "light" | "dark" }`. The plugin `api`
stays `1`: no local plugin reads `family` or `variant`.

### Schema

`theme_schema` describes the base table as `spec(plugins)` plus
`variants: { additionalProperties: spec(plugins) }`. `wallpaper_sources`
leaves `spec`. The top level allows plugin sections, so it keeps
`additionalProperties` open like `spec` today. `defaults` is not listed;
editors then flag nothing, but themectl fails with the migration message.

### Copy

"family" leaves messages, help text (`src/main.rs`), docs and the
installer output. `install` suggests `themectl set <first id>`, which is
either `name` or `name:variant`.

## Risks / Trade-offs

- [Existing `state.toml` and `[schedule]` hold `/` ids] -> `[schedule]`
  fails with the key and the new form; `refresh` and doctor name the old
  id; the user runs `themectl set` once. README notes the migration.
- [Theme repos break until updated] -> the error names the fix; the 8
  repos are edited right after this ships, before the release is
  announced.
- [Raycast and dango read `family` and `variant`] -> updated in their
  repos to split `id` at `:`.
- [A third-party plugin reads `ctx.theme.variant`] -> none known; the
  d.ts change makes TypeScript plugins fail to compile instead of
  silently getting `undefined`.
- [tokyo-night loses catppuccin's wallpapers] -> copied into its repo.
- [`themectl.lock` is shared through dotfiles, so machines can run
  different themectl versions] -> an old binary that runs `update` or
  `sync` gets theme repos in the new format, which fail to resolve; a new
  binary with old pinned commits fails until `update`. README tells users
  to upgrade themectl on every machine before `update` or `sync`.

## Migration Plan

1. Ship this change in the next release.
2. Update the 8 theme repos: drop the `[defaults]` header and the
   `defaults.` prefix, remove `wallpaper_sources`, move shared sibling
   images into `wallpaper/light/` or `wallpaper/dark/`, copy borrowed
   images, make everforest a theme without variants.
3. Update Raycast and dango to the new `list --json`.
4. Users: rewrite `[schedule]` ids, move images they want from
   `shared_wallpapers/` into their own themes, run `themectl set`.

Rollback: install the previous release; theme repos pinned in
`themectl.lock` keep their old commits until `themectl update`.
