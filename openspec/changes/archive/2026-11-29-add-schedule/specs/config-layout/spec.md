# Spec Delta

## MODIFIED Requirements

### Requirement: State file
The data folder SHALL hold `state.toml` with the current theme id, the current wallpaper path and the start time of the last schedule slot `themectl auto` applied. A missing state file SHALL mean no current theme and no applied slot.

#### Scenario: First run
- **WHEN** `state.toml` does not exist and the user runs `themectl current`
- **THEN** themectl reports that no theme is set and suggests `themectl set`

#### Scenario: State written after set
- **WHEN** `themectl set catppuccin/latte` finishes
- **THEN** `state.toml` names `catppuccin/latte` and the chosen wallpaper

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
