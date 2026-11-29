# Tasks

## 1. Lockfile and git

- [x] 1.1 `lock.rs`: load (missing file is empty), validation (parse errors, keys, url/path, subdir parts), save atomically and sorted, absolute `path` with `~`, entry folders; verify with tempfile tests for each lockfile-validation scenario and an `insta` snapshot of a written lockfile
- [x] 1.2 `git.rs`: init, fetch by `HEAD` or commit, `FETCH_HEAD` hash, detached checkout, dirty check, `show`, `.git` check and `GIT_CEILING_DIRECTORIES`, no prompts or stdin, error when git is missing; verify with tests against a local bare repo (`file:///` url) and a test where the target lies inside another repo and that repo stays unchanged

## 2. Loading from the lock

- [x] 2.1 `apply::targets` loads plugins from lock entries (subdir and path), reports missing git entries, missing path entries, folders without an entry and name mismatches; verify with tempfile tests for each case and that the existing apply tests still pass
- [x] 2.2 `Store` and wallpaper sources only see cloned families with a lock entry; verify with the theme-store "Cloned folder without lock entry" scenario as a test
- [x] 2.3 Warnings on `set`, `refresh` and `wallpaper set`: one sync hint for git entries, one line per missing path entry; verify with `assert_cmd` tests

## 3. Install and uninstall

- [x] 3.1 Install from git: url check, `.tmp` cleanup, fetch, kind detection, `--subdir` only for plugins, a resolvable variant for themes, names and conflicts, existing target folder refused, rename, lock entry; verify with tests for each package-install install scenario using local bare repos
- [x] 3.2 Plugin trust prompt for git and local plugins, `--yes` and the no-terminal rule; verify the declined and no-terminal scenarios with `assert_cmd` and a unit test of the prompt text
- [x] 3.3 Local plugins via `install <dir>`, refusal for local themes; verify with tests including "edit then set runs the edited code" and "Renamed in the manifest"
- [x] 3.4 Uninstall with `--theme`/`--plugin`, no `reset`, current-theme warning, local folder kept; verify with tests for each uninstall scenario

## 4. Update and sync

- [x] 4.1 Update: fetch default branch, old and new commit, manifest check with reinstall commands, local changes with confirm or `--yes`; verify with local bare repo tests for new commit, up to date, api change, missing manifest and local changes
- [x] 4.2 Sync: fetch missing git entries at the pinned commit, check out the pinned commit in existing clones, local changes like update, skip path entries, delete nothing; verify the new-machine and lock-moved scenarios with local bare repos

## 5. Discovery

- [x] 5.1 `plugin list` with `--json`, including builtins, sources and missing entries; verify with `assert_cmd` tests
- [x] 5.2 `search`: query building, merge by `full_name`, `GITHUB_TOKEN`, rate-limit mapping; verify parsing and status mapping with unit tests on saved responses, then manually once against GitHub

## 6. Doctor

- [x] 6.1 Doctor shows clone commits, lockfile errors, missing entries, clones off their pinned commit and folders without an entry, in text and `--json`; verify with `assert_cmd` tests for each theme-cli doctor scenario

## 7. Docs and migration

- [x] 7.1 Update `README.md` (install, uninstall, update, sync, search, plugin list, `themectl.lock` in dotfiles, `file://` only for one machine) and `docs/plugins.md` (develop with `install ./dir`, publish with the `themectl-plugin` topic); verify every command shown runs in a temp setup
- [ ] 7.2 Migrate this machine: remove the hand-copied families from `%LOCALAPPDATA%\themectl\themes`, install the 8 Themectl-Themes repos, check `themectl list` shows all 21 variants; verify `themectl doctor` reports no folders without an entry

## 8. Integration

- [ ] 8.1 Run `mise run check` locally and on the CI matrix; verify all three jobs pass on the PR
