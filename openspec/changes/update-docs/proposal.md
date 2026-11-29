# Proposal

## Why

The Rust version is about to replace the Go version on `main` and be
released as `1.0.0`. The README lacks install steps and a quick start,
mixes the user guide with the theme format, still lists the Go migration
as four short notes, and the repo name `themectl-cli` is stale in
`Cargo.toml`.

## What Changes

- `README.md` becomes the user guide: install, quick start, commands,
  folders, installing themes and plugins, settings, schedule, builtins,
  plugin list, coming from Go.
- New `docs/themes.md` for theme authors: format, variant merge, palette,
  derived colors, theme files for plugins, wallpapers, and sharing a
  family with the `themectl-theme` topic. The README links to it.
- Install section: the release installers built by `dist` (shell on macOS
  and Linux, PowerShell on Windows), `mise use github:Nico-Mayer/themectl`,
  `cargo install --git`; `git` is needed to install themes and plugins.
- Quick start: from nothing to a themed setup in five commands.
- Plugin list: the six repos in the `themectl` org, marked "not built
  yet".
- Coming from Go: the real migration steps.
- `Cargo.toml` `repository` and the git remote point at
  `Nico-Mayer/themectl`.
- The "This branch is a rewrite" note goes, since the merge follows.

Docs only: no behavior changes, so no spec changes.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

- `README.md`, new `docs/themes.md`, `docs/plugins.md` (links),
  `Cargo.toml`.
- The README schedule example stays: a unit test parses it.
- The installer and mise commands only work once `1.0.0` is released;
  they are checked at release.
