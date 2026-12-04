## MODIFIED Requirements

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
