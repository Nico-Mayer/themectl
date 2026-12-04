# Plugin Manifest Specification

## Purpose

Defines what a themectl plugin is on disk, which metadata it declares, and
how the CLI validates a plugin before it ever runs.

## Requirements

### Requirement: Plugin layout
A plugin SHALL be a directory containing `plugin.toml` and `index.js`. It MAY contain `theme.schema.json`, `settings.schema.json` and other files that `index.js` imports or uses as assets.

#### Scenario: Minimal plugin
- **WHEN** a directory contains a valid `plugin.toml` and an `index.js` that exports `apply`
- **THEN** themectl accepts it as a plugin

#### Scenario: Missing entry module
- **WHEN** a directory contains `plugin.toml` but no `index.js`
- **THEN** themectl rejects it and names the missing file

### Requirement: Manifest fields
`plugin.toml` SHALL declare `name`, `api` and `description`. It MAY declare `version` (display only), `platforms` (a subset of `macos`, `linux`, `windows`; all when absent) and `palette` (bool, default false).

#### Scenario: Required field missing
- **WHEN** `plugin.toml` has no `description`
- **THEN** themectl rejects the plugin and names the missing field

#### Scenario: Platforms omitted
- **WHEN** `plugin.toml` has no `platforms`
- **THEN** the plugin is active on macOS, Linux and Windows

#### Scenario: Unknown platform
- **WHEN** `platforms` contains a value other than `macos`, `linux` or `windows`
- **THEN** themectl rejects the plugin and names the value

### Requirement: Unknown manifest keys
At runtime themectl SHALL ignore unknown keys in `plugin.toml` so newer plugins load on older cores. `plugin check` SHALL report them as errors.

#### Scenario: Unknown key at runtime
- **WHEN** an enabled plugin's manifest has a key themectl does not know
- **THEN** the plugin still loads

#### Scenario: Unknown key in plugin check
- **WHEN** `themectl plugin check <dir>` reads a manifest with an unknown key
- **THEN** it reports the key as an error

### Requirement: Plugin names
`name` SHALL match `^[a-z0-9][a-z0-9-]*$` and SHALL NOT be a reserved name. Reserved names are the builtin names `system-appearance` and `wallpaper` and the core keys `appearance`, `palette`, `plugins`, `schedule`, `defaults` and `variants`.

#### Scenario: Invalid characters
- **WHEN** `name` is `Ghostty_Theme`
- **THEN** themectl rejects the plugin and states the allowed pattern

#### Scenario: Reserved name
- **WHEN** `name` is `palette`
- **THEN** themectl rejects the plugin and states that the name is reserved

#### Scenario: Old format key stays reserved
- **WHEN** `name` is `defaults`
- **THEN** themectl rejects the plugin and states that the name is reserved

### Requirement: API version
`api` SHALL be an integer naming the contract version the plugin targets. The core SHALL support `api = 1` and SHALL refuse to run a plugin whose `api` it does not support. The core SHALL NOT use a minimum core version.

#### Scenario: Unsupported API version
- **WHEN** an enabled plugin declares `api = 2` and the core supports only 1
- **THEN** the plugin is reported as failed, other plugins still run, and the message names the plugin, both versions and suggests updating themectl

### Requirement: Plugin schema files
When present, `theme.schema.json` SHALL describe the plugin's theme section and `settings.schema.json` SHALL describe its settings table. Each SHALL be valid JSON.

#### Scenario: Invalid schema file
- **WHEN** `theme.schema.json` is not valid JSON
- **THEN** `plugin check` reports the file and the parse error

### Requirement: Plugin check command
`themectl plugin check <dir>` SHALL validate the layout, manifest, name, `api`, schema files and that `index.js` loads and exports `apply` as a function and any of `check`, `supports` and `reset` as functions. It SHALL NOT run any hook. `--json` SHALL print `{ name, dir, valid, problems }` with the same exit code; `name` is null when the manifest gives none.

#### Scenario: Valid plugin
- **WHEN** a user runs `themectl plugin check ./my-plugin` on a valid plugin
- **THEN** it reports the plugin as valid and exits 0

#### Scenario: Several problems
- **WHEN** a plugin has an invalid name and `index.js` does not export `apply`
- **THEN** it reports both problems and exits non-zero

#### Scenario: No side effects
- **WHEN** `plugin check` loads a plugin whose `apply` writes a file
- **THEN** no file is written

#### Scenario: JSON with problems
- **WHEN** a plugin has two problems and the user runs `themectl plugin check ./my-plugin --json`
- **THEN** stdout is valid JSON with `valid` false and both problems in `problems`, and the exit code is non-zero

#### Scenario: JSON for a missing folder
- **WHEN** `<dir>` is not a directory and the user runs `themectl plugin check <dir> --json`
- **THEN** the message is text on stderr, stdout is empty and the exit code is non-zero
