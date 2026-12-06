## MODIFIED Requirements

### Requirement: Activity during long waits
A command that a person runs SHALL show an activity indicator while it waits on the network or on plugin code, when that wait lasts longer than a short moment (well under one second). The indicator SHALL name the action and, when useful, the affected object. When one wait covers several items, the indicator SHALL show how many items are done, how many there are in total, and the item that has been running the longest, and SHALL keep this current while the wait runs.

#### Scenario: Slow network step
- **WHEN** `themectl update nord` fetches that one entry and the fetch is still running after the short moment
- **THEN** an activity indicator that names that entry is visible until the fetch ends

#### Scenario: Several entries at once
- **WHEN** `themectl update` checks seven entries in parallel and the checks are still running after the short moment
- **THEN** one activity indicator names the action, the number of finished entries out of seven, and the entry that has been running the longest, until the last check ends

#### Scenario: Progress moves
- **WHEN** during a wait for 16 entries the entry shown as running the longest finishes
- **THEN** the indicator shows one more finished entry and names the next oldest running entry within a fraction of a second

#### Scenario: Fast step
- **WHEN** a waiting step ends within the short moment
- **THEN** no activity indicator is drawn for it

#### Scenario: Step ends
- **WHEN** a waiting step ends, with success or with failure
- **THEN** the activity indicator is removed and leaves no text behind
