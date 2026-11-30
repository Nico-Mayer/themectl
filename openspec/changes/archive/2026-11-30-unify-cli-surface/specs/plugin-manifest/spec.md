# Spec Delta

## MODIFIED Requirements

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
