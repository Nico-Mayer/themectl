# Proposal

## Why

Themes and plugins can only be added by copying folders into the data
folder by hand, and nothing carries them to another machine. Step 7 adds
installing from git, a lockfile shared through dotfiles, updates, a sync
for new machines and discovery, so the setup is reproducible.

## What Changes

- `themectl.lock` in the config root with `[themes.<name>]` and
  `[plugins.<name>]` entries: `url`, optional `subdir`, `commit`, or `path`
  for local plugins.
- `install <url> [--subdir x] [--name x] [--yes]`: fetches the repo, decides
  theme or plugin from `theme.toml` or `plugin.toml`, pins the commit.
  Plugins show their metadata and a trust warning and ask first.
- Strict lockfile validation and git safety: no git command outside its
  clone, no credential prompts, entries cannot point outside the data
  folder.
- `install <dir>`: adds a local plugin as a `path` entry, no copy.
- `uninstall <name> [--theme | --plugin]`, `update [name]`, `sync`.
- `search [query]`: GitHub repositories with the topic `themectl-theme` or
  `themectl-plugin`.
- `plugin list`: installed plugins with source and version.
- The lockfile becomes the source of truth: cloned themes and plugins load
  only when they have a lock entry; `set` and `doctor` report missing
  entries and folders without one.
- **BREAKING** for the current hand-copied setup: folders in the data
  folder without a lock entry stop loading until they are installed.

Out of scope: `url@tag` pins, publishing topics on GitHub, a registry or
index beyond the GitHub search API.

## Capabilities

### New Capabilities

- `package-install`: lockfile, install, uninstall, update and sync of
  themes and plugins.
- `package-discovery`: `search` and `plugin list`.

### Modified Capabilities

- `theme-store`: cloned theme families load only from lock entries.
- `theme-cli`: `doctor` and `set` report lock entries that are missing on
  disk and data folders without a lock entry.

## Impact

- New `src/core/lock.rs`, `src/core/git.rs`, `src/core/install.rs`,
  `src/cli/install.rs`; changes to `apply::targets`, `Store` and `doctor`.
- Needs the `git` binary for install, update and sync.
- `search` calls the GitHub REST API through `ureq`; `GITHUB_TOKEN` is used
  when set.
- All three platforms; paths in the lockfile use `~` for the home folder.
- Docs: README and `docs/plugins.md` (plugin development through
  `install ./dir`).
