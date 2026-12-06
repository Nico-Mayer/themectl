# Operation Feedback Specification

## Purpose

Defines when a `themectl` command must show that it is working, where that
feedback is drawn, and what stays unchanged for scripts and pipes.

## Requirements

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

### Requirement: Activity stays out of command output
The activity indicator SHALL be drawn on stderr and only when stderr is a terminal. Showing or hiding it SHALL NOT change stdout, JSON output or the exit code.

#### Scenario: stderr is not a terminal
- **WHEN** a command with a long wait runs with stderr redirected to a file or a pipe
- **THEN** no activity indicator and no control characters are written

#### Scenario: stdout is piped
- **WHEN** a command with a long wait runs with stdout piped and stderr on a terminal
- **THEN** the piped output is the same as without the activity indicator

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

### Requirement: Activity does not disturb prompts and log lines
The activity indicator SHALL NOT be drawn while a prompt waits for an answer. A log line written during a wait SHALL appear on its own line.

#### Scenario: Prompt during a multi-item command
- **WHEN** `themectl update` asks whether to discard local changes in one entry
- **THEN** no activity indicator is drawn until the prompt is answered

#### Scenario: Plugin logs during a wait
- **WHEN** a plugin logs a warning while the activity indicator is visible
- **THEN** the warning is printed on its own line without parts of the indicator

### Requirement: Interrupting stays unchanged
The activity indicator SHALL NOT change what Ctrl-C does, during a wait or at a prompt.

#### Scenario: Ctrl-C during a wait
- **WHEN** the user presses Ctrl-C while `themectl update` shows the activity indicator
- **THEN** the command stops, the cursor is visible, and the next `themectl update` starts without waiting for a lock

#### Scenario: Ctrl-C at a prompt after a wait
- **WHEN** `themectl install` showed the activity indicator during the download and the user presses Ctrl-C at the trust prompt
- **THEN** nothing is installed and the command reports it, as it does without an activity indicator

### Requirement: Future commands follow the same standard
A new or changed command that waits on the network or on plugin code SHALL be checked against this capability.

#### Scenario: New command with a network step
- **WHEN** a future change adds a command, or a step to a command, that can wait on the network or on plugin code
- **THEN** its acceptance checks cover the applicable requirements from this capability
