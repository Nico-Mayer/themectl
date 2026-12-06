## MODIFIED Requirements

### Requirement: Update
`themectl update [name]` SHALL ask the remote of every git entry, or the named one, for the commit of its default branch. An entry whose remote commit, pinned commit and clone commit are equal SHALL be reported "up to date" without a fetch. Other entries SHALL be fetched and moved, printing old and new short commits. A clone with local changes SHALL be moved only after confirmation that names it and says changes are lost; without a terminal it SHALL be skipped unless `--yes` is given.

#### Scenario: New commit
- **WHEN** the theme repo has a new commit
- **THEN** the clone and lock entry move to it and the output shows both short commits

#### Scenario: Local changes
- **WHEN** a cloned theme has edited files, its repo has a new commit, and the update runs without a terminal or `--yes`
- **THEN** it is skipped and the message names the folder

#### Scenario: Nothing new
- **WHEN** the remote commit of an entry equals its pinned commit and the clone is at that commit
- **THEN** the entry is reported "up to date" and nothing is fetched into its clone

#### Scenario: Local changes and nothing new
- **WHEN** a cloned theme has edited files and its repo has no new commit
- **THEN** it is reported "up to date" without a prompt and the edited files stay as they are

#### Scenario: Clone not at the pinned commit
- **WHEN** the remote commit equals the pinned commit but the clone is at another commit
- **THEN** the entry is handled like an entry with a new commit, including the local changes rule

### Requirement: Sync
`themectl sync` SHALL bring every git entry to its pinned commit: fetch missing entries and check out the pinned commit in existing clones. Clones with local changes SHALL follow the same confirmation or `--yes` rule as `update`. A clone already at its pinned commit SHALL be reported "up to date" without a prompt, even with local changes. It SHALL NOT delete folders without a lock entry and SHALL skip `path` entries.

#### Scenario: New machine
- **WHEN** the lockfile lists two themes and one plugin and the data folder is empty
- **THEN** all three are fetched at their pinned commits

#### Scenario: Lock moved on another machine
- **WHEN** the lock pins a newer commit than the local clone
- **THEN** sync checks out the pinned commit

#### Scenario: Local changes at the pinned commit
- **WHEN** a cloned theme at its pinned commit has edited files and sync runs without `--yes`
- **THEN** it is reported "up to date" without a prompt and the edited files stay as they are
