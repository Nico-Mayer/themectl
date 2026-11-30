# Spec Delta

## MODIFIED Requirements

### Requirement: Uninstall
`themectl uninstall <name>` (alias `rm`) SHALL remove the lock entry and the clone, without running the plugin's `reset`; a local plugin's folder SHALL be kept. When a theme and a plugin share the name, it SHALL require `--theme` or `--plugin`. A clone with local changes SHALL only be removed after confirmation or with `--yes`. Settings SHALL stay unchanged.

#### Scenario: Current theme removed
- **WHEN** the user uninstalls the family of the current theme
- **THEN** it is removed and a warning says the current theme is gone

#### Scenario: Edited clone
- **WHEN** a cloned theme has edited files and the user runs `themectl uninstall` without a terminal or `--yes`
- **THEN** nothing is removed and the message names the folder

#### Scenario: Unknown name
- **WHEN** no entry has that name
- **THEN** nothing changes and the message suggests `themectl plugin list` or `themectl list`

#### Scenario: Alias
- **WHEN** the user runs `themectl rm nord`
- **THEN** it behaves exactly like `themectl uninstall nord`
