# Spec Delta

## MODIFIED Requirements

### Requirement: Theme families
A theme family SHALL be a folder `<name>/` with a `theme.toml`, found in the own `themes/` of the config root and, for names with a `[themes.<name>]` lock entry, in the cloned `themes/` of the data folder. Family names SHALL match `^[a-z0-9][a-z0-9._-]*$`. When both places hold the same name, the own family SHALL win and `doctor` SHALL warn.

#### Scenario: Own family wins
- **WHEN** `catppuccin` exists in both theme folders
- **THEN** themes resolve from the config root's copy

#### Scenario: Folder without theme.toml
- **WHEN** `themes/notes/` has no `theme.toml`
- **THEN** it is not listed as a family

#### Scenario: Cloned folder without lock entry
- **WHEN** `<data>/themes/nord/` exists but `themectl.lock` has no `[themes.nord]`
- **THEN** `nord` is not listed, `nord/dark` does not resolve, and it is not used as a wallpaper source
