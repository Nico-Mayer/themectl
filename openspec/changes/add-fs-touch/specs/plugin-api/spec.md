# Spec Delta

## ADDED Requirements

### Requirement: Touch a file
`fs.touch(path)` SHALL set the modified time of `path` to now without changing its content. On Windows, when `path` is a symlink, it SHALL update the link itself and leave the target alone; on macOS and Linux it MAY follow the link. A missing `path` SHALL be left alone without an error. A touched file SHALL NOT be reported as changed.

#### Scenario: Reload trigger through a symlink on Windows
- **WHEN** a plugin on Windows touches `settings.json`, a symlink into a dotfiles repo
- **THEN** the link's modified time is now, the target's modified time and the content stay the same

#### Scenario: Regular file
- **WHEN** a plugin touches a regular file
- **THEN** its modified time is now and its content is the same

#### Scenario: Missing file
- **WHEN** a plugin touches a path that does not exist
- **THEN** no file is created and the hook continues

#### Scenario: Not a change
- **WHEN** a plugin only touches a file during `apply`
- **THEN** the outcome is unchanged, not updated

#### Scenario: Feature detection
- **WHEN** a plugin checks `typeof fs.touch === "function"`
- **THEN** it is true, and `themectl.d.ts` declares `touch(path: string): void`
