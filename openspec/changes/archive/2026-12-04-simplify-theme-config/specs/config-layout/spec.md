## MODIFIED Requirements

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
