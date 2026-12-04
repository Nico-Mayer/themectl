# Config Layout Specification

## Purpose

Defines where themectl keeps shared configuration, per-machine data and
state, what `themectl.toml` contains, and which files the core generates.

## Requirements

### Requirement: Config root
The config root SHALL be `~/.config/themectl` on every OS, as in the Go version. `THEMECTL_CONFIG_DIR` SHALL override it. It holds the own `themes/`, `themectl.toml`, `themectl.lock` and the generated `schemas/` and `themectl.d.ts`.

#### Scenario: Default location
- **WHEN** `THEMECTL_CONFIG_DIR` is unset
- **THEN** themectl reads `~/.config/themectl/themectl.toml`

#### Scenario: Override
- **WHEN** `THEMECTL_CONFIG_DIR=/tmp/cfg` is set
- **THEN** themectl reads `/tmp/cfg/themectl.toml` and `/tmp/cfg/themes/`

#### Scenario: Old shared wallpapers folder
- **WHEN** the config root still has `shared_wallpapers/`
- **THEN** themectl ignores it and uses none of its images

### Requirement: Data folder
The data folder SHALL be `$XDG_DATA_HOME/themectl` (default `~/.local/share/themectl`) on macOS and Linux and `%LOCALAPPDATA%\themectl` on Windows. `THEMECTL_DATA_DIR` SHALL override it. It holds cloned `themes/` and `plugins/` and the state file, and is never meant for dotfiles.

#### Scenario: Windows location
- **WHEN** themectl runs on Windows without an override
- **THEN** the data folder is `%LOCALAPPDATA%\themectl`, not the roaming AppData folder

### Requirement: State file
The data folder SHALL hold `state.toml` with the current theme id, the current wallpaper path and the start time of the last schedule slot `themectl auto` applied. A missing state file SHALL mean no current theme and no applied slot.

#### Scenario: First run
- **WHEN** `state.toml` does not exist and the user runs `themectl current`
- **THEN** themectl reports that no theme is set and suggests `themectl set`

#### Scenario: State written after set
- **WHEN** `themectl set catppuccin:latte` finishes
- **THEN** `state.toml` names `catppuccin:latte` and the chosen wallpaper

#### Scenario: Manual set keeps the slot
- **WHEN** `themectl set` runs after `auto` applied a slot
- **THEN** `state.toml` keeps the recorded slot start

### Requirement: Settings file
`themectl.toml` SHALL be optional. It MAY hold `plugins = [...]` (the enable list), `[schedule]`, and one `[<name>]` table per plugin or builtin. Inside such a table, the key `palette` (`"fallback"` or `"never"`) SHALL belong to the core; all other keys are the plugin's settings. `[schedule]` SHALL belong to the core and SHALL NOT reach any plugin.

#### Scenario: No settings file
- **WHEN** `themectl.toml` does not exist
- **THEN** every installed plugin and builtin is enabled and gets empty settings

#### Scenario: Invalid palette switch
- **WHEN** `[ghostty]` sets `palette = "sometimes"`
- **THEN** themectl stops with a message naming the file, the table and the allowed values

#### Scenario: Unknown plugin in the enable list
- **WHEN** `plugins = ["ghostty", "nope"]` and no plugin or builtin is named `nope`
- **THEN** themectl warns that `nope` is not installed and runs the others

#### Scenario: Schedule in the settings schema
- **WHEN** the core writes `schemas/settings.schema.json`
- **THEN** it describes `[schedule]` with its `light` and `dark` slots

### Requirement: Generated files
On every command that loads plugins, the core SHALL write `schemas/theme.schema.json`, `schemas/settings.schema.json` and `themectl.d.ts` into the config root when their content differs. The theme schema SHALL describe `appearance`, `palette` and `variants` and include each installed plugin's `theme.schema.json` as the schema of its section; the settings schema SHALL do the same with `settings.schema.json`.

#### Scenario: Plugin schema included
- **WHEN** plugin `ghostty` ships `theme.schema.json`
- **THEN** `schemas/theme.schema.json` uses it for the top-level `[ghostty]` and `[variants.<v>.ghostty]`

#### Scenario: Unchanged files untouched
- **WHEN** nothing about the plugins changed since the last run
- **THEN** the generated files are not rewritten

### Requirement: Published theme schema
The repository SHALL contain `schemas/theme.schema.json`, published at `https://raw.githubusercontent.com/Nico-Mayer/themectl/main/schemas/theme.schema.json`, describing `appearance`, `palette` and `variants` and allowing any other table as a plugin section. It SHALL equal the theme schema the core generates without plugins.

#### Scenario: Code changes the theme format
- **WHEN** a core key changes and `schemas/theme.schema.json` is not regenerated
- **THEN** the test suite fails and names the command that regenerates it
