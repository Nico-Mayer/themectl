## MODIFIED Requirements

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

### Requirement: Doctor
`themectl doctor` SHALL show the config root, data folder, current theme, whether settings and the current theme load, and for each target its source (builtin, clone with short commit, or local path), whether it is enabled and active on this platform, whether `check` passes, and whether it supports the current theme, without running `apply` or `reset`. It SHALL warn about themes in both theme folders. `--json` SHALL print the same data.

#### Scenario: Unhealthy plugin
- **WHEN** a plugin's `check` throws "not installed"
- **THEN** doctor shows that message for the plugin and runs no `apply`

#### Scenario: Current theme with an old id
- **WHEN** `state.toml` names `catppuccin/latte`
- **THEN** doctor reports that the current theme does not load and names the id

### Requirement: Wallpaper list
`themectl wallpaper list [id]` (alias `ls`) SHALL print the absolute path of every wallpaper candidate of a theme, one per line (default: the current theme). `--json` SHALL print an array of `{ path }`.

#### Scenario: Other theme
- **WHEN** the user runs `themectl wallpaper ls nord:night`
- **THEN** the candidates of `nord:night` are printed and nothing is applied

#### Scenario: JSON without candidates
- **WHEN** the theme has no wallpapers and the user runs `themectl wallpaper list --json`
- **THEN** stdout is `[]` and the exit code is 0
