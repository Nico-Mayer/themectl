# Theme CLI Specification

## Purpose

Defines the user commands of the core: choosing and applying themes,
changing the wallpaper, checking the setup, and the shape of their output.

## Requirements

### Requirement: List themes
`themectl list` (alias `ls`) SHALL print every theme id with its appearance and mark the current one in text, not only by color. `--light` and `--dark` SHALL filter; `--json` SHALL print an array of `{ id, appearance, current }`.

#### Scenario: Current marked
- **WHEN** `catppuccin:latte` is current
- **THEN** its line is marked as current in words or a labeled column

#### Scenario: JSON
- **WHEN** the user runs `themectl list --json`
- **THEN** stdout is valid JSON and nothing else, and no entry has `family` or `variant`

### Requirement: Set a theme
`themectl set <id>` SHALL resolve the theme, pick a wallpaper, run all enabled targets, save the state and print one line per target. It SHALL have no alias. `themectl set random` with optional `--light` or `--dark` SHALL apply a random theme. Without an id, a picker SHALL open when stdin and stdout are both terminals; otherwise the command SHALL fail without prompting and suggest `themectl list`. This rule SHALL hold for every picker.

#### Scenario: Unknown theme
- **WHEN** the user runs `themectl set nope:x`
- **THEN** nothing is applied and the message names `nope:x` and suggests `themectl list`

#### Scenario: Partial failure
- **WHEN** one plugin fails and the others succeed
- **THEN** the state names the new theme, every target has a result line, and the exit code is 1

#### Scenario: No terminal, no id
- **WHEN** `themectl set` runs with stdin not a terminal
- **THEN** it fails without prompting and suggests `themectl list`

### Requirement: Result lines
Each target that ran SHALL get one line with its name and its outcome in words: updated (with what changed at `-v`: files, or a setting such as the wallpaper), unchanged, skipped with the reason, or failed with the error. Output has no color. Targets filtered out by platform or enable list SHALL get no line.

#### Scenario: Skipped plugin
- **WHEN** `nvim` is skipped because the theme has no `nvim` section
- **THEN** its line says it was skipped and why

### Requirement: Current theme
`themectl current` SHALL print the current theme id; `--json` SHALL print `{ id, appearance, wallpaper }`.

#### Scenario: Nothing set
- **WHEN** no theme was set on this machine
- **THEN** it says so, suggests `themectl set`, and exits 1

### Requirement: Refresh
`themectl refresh` SHALL apply the current theme again with the current wallpaper.

#### Scenario: Refresh keeps the wallpaper
- **WHEN** the user runs `themectl refresh`
- **THEN** `ctx.wallpaper` is the wallpaper from the state file

### Requirement: Wallpaper commands
`themectl wallpaper set <file>` SHALL use that file; `wallpaper set random` SHALL pick a new candidate of the current theme; `wallpaper set` without a value SHALL open a picker of the current theme's candidates. A file named `random` SHALL be given with a path, such as `./random`. Setting a wallpaper SHALL apply the current theme again with that wallpaper and save it in the state. `themectl wallpaper` without a subcommand SHALL print help.

#### Scenario: Set a file
- **WHEN** the user runs `themectl wallpaper set ~/pics/x.png`
- **THEN** all targets run with `ctx.wallpaper` set to that file and the state records it

#### Scenario: Wallpaper picker without a terminal
- **WHEN** `themectl wallpaper set` runs with stdout redirected
- **THEN** it fails without prompting and suggests `themectl wallpaper set random`

#### Scenario: Relative file
- **WHEN** the user runs `themectl wallpaper set x.png` in `~/pics`
- **THEN** the state records the absolute path `~/pics/x.png` expanded

#### Scenario: Missing file
- **WHEN** the file does not exist
- **THEN** nothing runs and the message names the path

#### Scenario: Random
- **WHEN** the theme has two candidates and the user runs `themectl wallpaper set random`
- **THEN** the candidate that is not the current wallpaper is applied

#### Scenario: File named random
- **WHEN** the user runs `themectl wallpaper set ./random` and that file exists
- **THEN** that file is used, not a random candidate

#### Scenario: No candidates
- **WHEN** the theme has no wallpapers and the user runs `themectl wallpaper set random` or `themectl wallpaper set`
- **THEN** nothing runs and the message suggests `themectl wallpaper set <file>`

#### Scenario: Bare wallpaper
- **WHEN** the user runs `themectl wallpaper`
- **THEN** it prints the help of the group and opens no picker

### Requirement: Doctor
`themectl doctor` SHALL show the config root, data folder, current theme, whether settings and the current theme load, and for each target its source (builtin, clone with short commit, or local path), whether it is enabled and active on this platform, whether `check` passes, and whether it supports the current theme, without running `apply` or `reset`. It SHALL warn about themes in both theme folders. `--json` SHALL print the same data.

#### Scenario: Unhealthy plugin
- **WHEN** a plugin's `check` throws "not installed"
- **THEN** doctor shows that message for the plugin and runs no `apply`

#### Scenario: Current theme with an old id
- **WHEN** `state.toml` names `catppuccin/latte`
- **THEN** doctor reports that the current theme does not load and names the id

### Requirement: Doctor lock checks
`themectl doctor` SHALL show whether `themectl.lock` loads and warn about git entries missing on disk or at another commit than pinned, missing `path` entries, and data folders without a lock entry.

#### Scenario: Missing lock entries
- **WHEN** the lockfile lists a theme that is not cloned on this machine
- **THEN** doctor names it and suggests `themectl sync`

#### Scenario: Clone behind the lock
- **WHEN** a clone's commit differs from the pinned commit
- **THEN** doctor names the entry and suggests `themectl sync`

#### Scenario: Folder without lock entry
- **WHEN** `<data>/plugins/old/` exists but the lockfile has no `old` entry
- **THEN** doctor names the folder and says it is not loaded

### Requirement: Cache clear
`themectl cache clear` SHALL delete the downloaded asset cache and nothing else.

#### Scenario: Data folder untouched
- **WHEN** the cache and the data folder share a parent folder on Windows
- **THEN** only the asset cache is removed

### Requirement: Shell completions
`themectl completions <shell>` SHALL print a completion script for bash, zsh, fish, PowerShell or elvish.

#### Scenario: Fish
- **WHEN** the user runs `themectl completions fish`
- **THEN** stdout is a fish completion script

### Requirement: Missing lock entries on set
`themectl set`, `refresh` and `wallpaper set` SHALL warn once when git entries are missing on disk and suggest `themectl sync`, warn per missing `path` entry without that hint, and still apply the theme with what is installed.

#### Scenario: New machine before sync
- **WHEN** the lockfile lists plugins that are not cloned yet
- **THEN** the theme applies to the installed targets and one warning suggests `themectl sync`

### Requirement: Wallpaper list
`themectl wallpaper list [id]` (alias `ls`) SHALL print the absolute path of every wallpaper candidate of a theme, one per line (default: the current theme). `--json` SHALL print an array of `{ path }`.

#### Scenario: Other theme
- **WHEN** the user runs `themectl wallpaper ls nord:night`
- **THEN** the candidates of `nord:night` are printed and nothing is applied

#### Scenario: JSON without candidates
- **WHEN** the theme has no wallpapers and the user runs `themectl wallpaper list --json`
- **THEN** stdout is `[]` and the exit code is 0
