# Proposal

## Why

The windows-terminal plugin writes its color scheme into a fragment file,
but Windows Terminal only reloads when `settings.json` changes. That file
is the user's own config in dotfiles, so the plugin must not rewrite it.
Updating its modified time triggers the reload without changing content.

## What Changes

- New `fs.touch(path)` in the plugin API: sets the modified time of the
  path to now. On Windows a symlink's own time changes, not its target's;
  macOS and Linux follow the link. A missing path is left alone; touch
  never creates files.
- `themectl.d.ts` declares it; plugins feature-detect it with
  `typeof fs.touch === "function"`.
- A touched file does not count as changed in the outcome, since its
  content stays the same.

## Capabilities

### New Capabilities

### Modified Capabilities

- `plugin-api`: `fs` gains `touch`.

## Impact

- `src/plugin/api/fs.rs`, `src/plugin/api/mod.rs`,
  `src/plugin/api/themectl.js`, `src/plugin/themectl.d.ts`,
  `docs/plugins.md`, `AGENTS.md`.
- No new dependency: std's `OpenOptionsExt` opens the link itself on
  Windows.
- All three platforms; the symlink case differs on Windows. Only Windows
  has a plugin that needs it now.
