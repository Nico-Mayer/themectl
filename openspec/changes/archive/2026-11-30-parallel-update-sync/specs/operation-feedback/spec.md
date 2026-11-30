# Spec Delta

## MODIFIED Requirements

### Requirement: Activity during long waits
A command that a person runs SHALL show an activity indicator while it waits on the network or on plugin code, when that wait lasts longer than a short moment (well under one second). The indicator SHALL name the action and, when useful, the affected object. When one wait covers several items at once, the indicator SHALL name how many items it covers.

#### Scenario: Slow network step
- **WHEN** `themectl update nord` fetches that one entry and the fetch is still running after the short moment
- **THEN** an activity indicator that names that entry is visible until the fetch ends

#### Scenario: Several entries at once
- **WHEN** `themectl update` fetches seven entries in parallel and the fetches are still running after the short moment
- **THEN** one activity indicator that names the action and the seven entries is visible until the last fetch ends

#### Scenario: Fast step
- **WHEN** a waiting step ends within the short moment
- **THEN** no activity indicator is drawn for it

#### Scenario: Step ends
- **WHEN** a waiting step ends, with success or with failure
- **THEN** the activity indicator is removed and leaves no text behind

### Requirement: Results appear per item
A command that handles several items SHALL print one result line per item, in the same order and with the same text and alignment as a full result table. When items wait on the network in parallel, their lines SHALL be printed after that wait, each one when its item is applied and before the next item is applied.

#### Scenario: Update of several entries
- **WHEN** `themectl update` handles three git entries
- **THEN** three result lines are printed in lock file order, each after the entry was moved or left as it is

#### Scenario: Aligned columns
- **WHEN** result lines are printed one by one
- **THEN** their status column starts at the same position on every line

#### Scenario: Run is stopped after a result line
- **WHEN** `themectl update` printed that an entry moved to a new commit and the run is stopped before it ends
- **THEN** `themectl.lock` already pins that entry to the new commit
