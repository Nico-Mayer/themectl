# Proposal

## Why

The Rust rewrite moves all app support out of the core and into plugins.
Plugin authors, builtins and the core need one fixed contract before any of
them can be built: what a plugin is, when its hooks run, what they receive
and which helpers they can call.

## What Changes

- Plugin manifest `plugin.toml` with `name`, `api`, `description` and
  optional `version`, `platforms` and `palette`; optional
  `theme.schema.json` and `settings.schema.json`.
- An ES module `index.js` that exports `apply` and optionally `check`,
  `supports` and `reset`.
- Hook lifecycle shared by JS plugins and Rust builtins: platform filter,
  `supports`, auto-`reset` when unsupported, `check`, `apply`. One failing
  plugin never stops the others.
- One `ctx` object for every hook: theme, merged section, full palette,
  plugin settings, wallpaper and platform.
- Plugin host on `rquickjs`: one runtime per plugin on its own thread,
  plugins run in parallel, about 30 s timeout per hook.
- Built-in `themectl` module: `paths`, `fs`, `edit` (with
  `edit.replace`), `exec`, `which`, `asset`, `color`, `log`.
- Hand-written `themectl.d.ts`, embedded in the binary, written to the
  config root, with a drift test.
- `themectl plugin check <dir>` validates a plugin without running it.

Out of scope, each in a later change: theme parsing, variant merge and
palette derivation (core); plugin install, `plugins.lock`, update, sync and
discovery; the `system-appearance` and `wallpaper` builtins; the schedule;
`set --dry-run`.

## Capabilities

### New Capabilities

- `plugin-manifest`: plugin layout, `plugin.toml` fields, naming and
  reserved names, API versioning, validation through `plugin check`.
- `plugin-lifecycle`: which plugins run, hook order, `ctx`, results,
  failure isolation, parallelism and timeouts, shared by builtins.
- `plugin-api`: the `themectl` JS module and its type declarations.

### Modified Capabilities

None.

## Impact

- New code under `src/plugin/` (manifest, host, API) and a `plugin check`
  subcommand.
- Adds `rquickjs` 0.15, `toml_edit`, `jsonc-parser` (`cst`), `ureq`,
  `etcetera`, `serde`/`toml`, `tracing-subscriber`, `which` and `sha2` to
  `Cargo.toml`.
- CI runs on Linux, macOS and Windows.
- The core change (step 5) builds `ctx` from real themes and settings and
  calls the host from `set`; until then the host is tested with fixtures.
- All three platforms; `paths` and `exec` differ per OS.
