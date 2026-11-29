# Spec Delta

## MODIFIED Requirements

### Requirement: Doctor
`themectl doctor` SHALL show the config root, data folder, current theme, whether settings, the lockfile and the current theme load, and for each target its source (builtin, clone with short commit, or local path), whether it is enabled and active on this platform, whether `check` passes, and whether it supports the current theme, without running `apply` or `reset`. It SHALL warn about families in both theme folders, git entries missing on disk or at another commit than pinned, missing `path` entries, and data folders without a lock entry. `--json` SHALL print the same data.

#### Scenario: Unhealthy plugin
- **WHEN** a plugin's `check` throws "not installed"
- **THEN** doctor shows that message for the plugin and runs no `apply`

#### Scenario: Missing lock entries
- **WHEN** the lockfile lists a theme that is not cloned on this machine
- **THEN** doctor names it and suggests `themectl sync`

#### Scenario: Clone behind the lock
- **WHEN** a clone's commit differs from the pinned commit
- **THEN** doctor names the entry and suggests `themectl sync`

#### Scenario: Folder without lock entry
- **WHEN** `<data>/plugins/old/` exists but the lockfile has no `old` entry
- **THEN** doctor names the folder and says it is not loaded

## ADDED Requirements

### Requirement: Missing lock entries on set
`themectl set`, `refresh` and `wallpaper set` SHALL warn once when git entries are missing on disk and suggest `themectl sync`, warn per missing `path` entry without that hint, and still apply the theme with what is installed.

#### Scenario: New machine before sync
- **WHEN** the lockfile lists plugins that are not cloned yet
- **THEN** the theme applies to the installed targets and one warning suggests `themectl sync`
