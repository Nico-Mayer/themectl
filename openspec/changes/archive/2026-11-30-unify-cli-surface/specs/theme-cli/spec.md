# Spec Delta

## MODIFIED Requirements

### Requirement: Set a theme
`themectl set <id>` SHALL resolve the theme, pick a wallpaper, run all enabled targets, save the state and print one line per target. It SHALL have no alias. `themectl set random` with optional `--light` or `--dark` SHALL apply a random theme. Without an id, a picker SHALL open when stdin and stdout are both terminals; otherwise the command SHALL fail without prompting and suggest `themectl list`. This rule SHALL hold for every picker.

#### Scenario: Unknown theme
- **WHEN** the user runs `themectl set nope/x`
- **THEN** nothing is applied and the message names `nope/x` and suggests `themectl list`

#### Scenario: Partial failure
- **WHEN** one plugin fails and the others succeed
- **THEN** the state names the new theme, every target has a result line, and the exit code is 1

#### Scenario: No terminal, no id
- **WHEN** `themectl set` runs with stdin not a terminal
- **THEN** it fails without prompting and suggests `themectl list`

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

## ADDED Requirements

### Requirement: Wallpaper list
`themectl wallpaper list [id]` (alias `ls`) SHALL print the absolute path of every wallpaper candidate of a theme, one per line (default: the current theme). `--json` SHALL print an array of `{ path }`.

#### Scenario: Other theme
- **WHEN** the user runs `themectl wallpaper ls nord/night`
- **THEN** the candidates of `nord/night` are printed and nothing is applied

#### Scenario: JSON without candidates
- **WHEN** the theme has no wallpapers and the user runs `themectl wallpaper list --json`
- **THEN** stdout is `[]` and the exit code is 0
