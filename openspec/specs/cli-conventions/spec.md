# cli-conventions Specification

## Purpose
Defines the rules every `themectl` command follows for names, aliases,
placement, values and flags, so the same word and the same flag behave the
same way everywhere and a new command fits without a new decision.

## Requirements

### Requirement: One meaning per verb
A verb SHALL have one meaning in every command that uses it. `install`, `uninstall` and `update` SHALL only act on themes and plugins. A command that does something else SHALL use another verb.

#### Scenario: Schedule job
- **WHEN** the user wants to register or remove the schedule job
- **THEN** the commands are `themectl schedule enable` and `themectl schedule disable`, not `install` and `uninstall`

#### Scenario: Old schedule verb
- **WHEN** the user runs `themectl schedule install`
- **THEN** it fails as an unknown command and registers nothing

### Requirement: Alias table
A command SHALL have an alias only when this table gives one, and the table applies at every level: `list` has `ls`, `uninstall` has `rm`. No other command and no group SHALL have an alias. Every alias SHALL show in help.

#### Scenario: List in a group
- **WHEN** the user runs `themectl wallpaper ls` or `themectl plugin ls`
- **THEN** it behaves exactly like `wallpaper list` or `plugin list`

#### Scenario: Removed alias
- **WHEN** the user runs `themectl use nord/night` or `themectl apply nord/night`
- **THEN** it fails as an unknown command and applies nothing

#### Scenario: No group alias
- **WHEN** the user runs `themectl wall list`
- **THEN** it fails as an unknown command

### Requirement: Command placement
A top-level command SHALL act on themes, on themes and plugins together, or on themectl itself (`doctor`, `completions`, `auto`). Commands about one other thing SHALL live in a group named for it, such as `wallpaper`, `plugin`, `schedule` and `cache`. A group run without a subcommand SHALL print that group's help and change nothing.

#### Scenario: Bare group
- **WHEN** the user runs `themectl wallpaper`, `themectl plugin`, `themectl schedule` or `themectl cache`
- **THEN** it prints the help of that group, opens no picker and changes nothing

### Requirement: A missing value opens a picker
A `set` command run without its value SHALL open a picker for that value when stdin and stdout are both terminals. Otherwise it SHALL fail without prompting and name the command to run instead.

#### Scenario: Theme and wallpaper
- **WHEN** the user runs `themectl set` or `themectl wallpaper set` in a terminal
- **THEN** a picker opens for the theme or for the wallpaper

#### Scenario: No terminal
- **WHEN** either command runs with stdout redirected
- **THEN** it fails without prompting and suggests a command that needs no picker

### Requirement: Random is a value
Where a command can pick at random, the user SHALL ask for it with the value `random` in place of the item, not with a flag. This matches `theme = "random"` in `[schedule]`.

#### Scenario: Random theme and wallpaper
- **WHEN** the user runs `themectl set random` or `themectl wallpaper set random`
- **THEN** a random theme or a random wallpaper of the current theme is applied

#### Scenario: Old flag
- **WHEN** the user runs `themectl wallpaper set --random`
- **THEN** it fails as an unknown flag and changes nothing

### Requirement: JSON on read commands
Every command that only reads and changes nothing SHALL accept `--json`: `list`, `current`, `doctor`, `search`, `wallpaper list`, `plugin list`, `plugin check` and `schedule status`. On success stdout SHALL be valid JSON and nothing else. A failure to run SHALL stay text on stderr with the same exit code as without `--json`; a check that ran and found problems is a result and SHALL be JSON. `completions` is the one exception, because its output is a script.

#### Scenario: Read command
- **WHEN** the user runs `themectl wallpaper list --json`
- **THEN** stdout is valid JSON and nothing else

#### Scenario: Failure with JSON
- **WHEN** `themectl current --json` runs and no theme is set
- **THEN** the message is text on stderr, stdout is empty and the exit code is 1

#### Scenario: Check result with problems
- **WHEN** `themectl plugin check <dir> --json` finds problems in a plugin
- **THEN** stdout is valid JSON that lists them and the exit code is non-zero

### Requirement: Short flag table
A flag SHALL have a short form only when this table gives one: `--verbose` is `-v`, `--yes` is `-y`, `--help` is `-h`, `--version` is `-V`. Every other flag SHALL be long only.

#### Scenario: Long only
- **WHEN** the user runs `themectl list -l`
- **THEN** it fails as an unknown flag; `themectl list --light` works

### Requirement: Conventions are checked
The test suite SHALL fail when a command has an alias or a short flag outside the tables, when a `list` or `uninstall` command lacks its alias, when a group can run without a subcommand, or when a command lacks `--json` and is not on the list of commands that change something. A new command SHALL either have `--json` or be added to that list before the check passes.

#### Scenario: New list command without alias
- **WHEN** a change adds `themectl foo list` without the alias `ls`
- **THEN** the test suite fails and names the command

#### Scenario: New command without a decision
- **WHEN** a change adds a command that has no `--json` and is not on the list of commands that change something
- **THEN** the test suite fails and names the command
