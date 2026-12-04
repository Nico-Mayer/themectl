# Theme Schedule Specification

## Purpose

Switches between a light and a dark theme at configured times of day,
driven by an OS timer that runs `themectl auto`, without a daemon.

## Requirements

### Requirement: Schedule settings
`themectl.toml` MAY hold `[schedule]` with two required slots, `light` and `dark`, each `{ at = "HH:MM", theme }`. `at` SHALL be a 24-hour local time and the two slots SHALL differ. `theme` SHALL be a theme id (`name` or `name:variant`), the word `random`, or a non-empty list of theme ids. An invalid `[schedule]` SHALL stop every command with a message naming the file and the key.

#### Scenario: Valid schedule
- **WHEN** `[schedule]` sets `light = { at = "07:00", theme = "random" }` and `dark = { at = "19:00", theme = ["nord:night", "everforest"] }`
- **THEN** themectl accepts it

#### Scenario: Old id form
- **WHEN** `[schedule.dark]` sets `theme = "nord/night"`
- **THEN** themectl stops and the message names `schedule.dark.theme` and the `name` or `name:variant` form

#### Scenario: Bad time
- **WHEN** `[schedule.light]` sets `at = "7am"`
- **THEN** themectl stops and the message names `schedule.light.at` and the `HH:MM` format

#### Scenario: Missing slot
- **WHEN** `[schedule]` has `light` but no `dark`
- **THEN** themectl stops and the message names the missing `dark` slot

#### Scenario: Same time
- **WHEN** both slots use `at = "07:00"`
- **THEN** themectl stops and says the slots need different times

### Requirement: Active slot
The active slot SHALL be the slot whose most recent start, in local time, is the latest. A slot's most recent start SHALL be today at `at` when that time has passed, otherwise yesterday at `at`. Daylight saving changes SHALL NOT make a slot start twice or not at all on one day. A recorded slot start later than now (the clock moved back) SHALL count as no record.

#### Scenario: Evening
- **WHEN** light starts at 07:00, dark at 19:00 and it is 22:30
- **THEN** the dark slot is active and started today at 19:00

#### Scenario: After midnight
- **WHEN** light starts at 07:00, dark at 19:00 and it is 02:00
- **THEN** the dark slot is active and started yesterday at 19:00

### Requirement: Auto applies once per slot
`themectl auto` SHALL apply the active slot's theme only when `state.toml` records no slot start or one earlier than the active slot's start; otherwise it SHALL change nothing. After applying, it SHALL record the active slot's start even when a plugin failed, so a failing plugin does not cause a new pick every run.

#### Scenario: Manual set is kept
- **WHEN** auto applied the dark slot at 19:00 and the user then runs `themectl set nord:day`
- **THEN** later `auto` runs before 07:00 change nothing and `nord:day` stays

#### Scenario: Missed slot
- **WHEN** the machine slept from 18:00 to 21:00 and `auto` runs at 21:03
- **THEN** the dark slot's theme is applied

#### Scenario: Nothing to do
- **WHEN** the active slot's start is already recorded
- **THEN** `auto` applies nothing and exits 0

### Requirement: Slot theme choice
For a theme id, `auto` SHALL apply that theme. For `random`, it SHALL pick like `set random` with the slot's appearance. For a list, it SHALL pick uniformly among the resolvable listed themes other than the current one, or the current one when it is the only one. Like `set`, it SHALL pick a new wallpaper for the theme.

#### Scenario: Random dark
- **WHEN** the dark slot starts with `theme = "random"`
- **THEN** a dark theme other than the current one is applied

#### Scenario: List with a missing theme
- **WHEN** the list holds `nord:night` and `gone:x`, and `gone:x` does not resolve
- **THEN** `nord:night` is applied and the log warns about `gone:x`

#### Scenario: Nothing resolves
- **WHEN** no listed theme resolves
- **THEN** `auto` applies nothing, does not record the slot, logs the error and exits 1

### Requirement: Auto output
`themectl auto` SHALL never prompt and SHALL print nothing when it succeeds. It SHALL append a timestamped line to `<data>/auto.log` for every theme it applies and for every warning and error, and SHALL exit 1 when the theme could not be applied or a plugin failed. Without `[schedule]` it SHALL do nothing and exit 0.

#### Scenario: Broken settings
- **WHEN** `themectl.toml` has an invalid `[schedule]` and the job runs `auto`
- **THEN** `auto.log` records the error with the file and key, and the exit code is 1

#### Scenario: Plugin fails
- **WHEN** a plugin's `apply` throws during `auto`
- **THEN** the other plugins still run, `auto.log` names the plugin and the error, and the exit code is 1

#### Scenario: No schedule
- **WHEN** `themectl.toml` has no `[schedule]`
- **THEN** `auto` prints nothing, writes no log and exits 0

### Requirement: Background job stays invisible
The job SHALL run in the user's desktop session and SHALL NOT open a window. On Windows it SHALL start themectl through `conhost.exe --headless`. On macOS it SHALL start the themectl binary directly, so the Automation prompt for System Events names themectl.

#### Scenario: Windows run
- **WHEN** the task runs on Windows 11 with Windows Terminal as the default terminal
- **THEN** no window appears and the theme switches

#### Scenario: macOS permission denied
- **WHEN** the user denied themectl control of System Events
- **THEN** `system-appearance` fails during `auto` and `auto.log` records the osascript message

### Requirement: Schedule status
`themectl schedule status` SHALL show whether the job is registered, the binary it runs and whether that file exists, both slots, the active slot with its theme and the next switch time, and the last error line from `auto.log` when the last logged run failed. `--json` SHALL print `{ registered, binary, binary_exists, schedule, last_error }`; `schedule` is null without `[schedule]`, else `{ light, dark, active, next }`.

#### Scenario: Stale binary
- **WHEN** the job runs a path that no longer exists
- **THEN** status says so and suggests `themectl schedule enable`

#### Scenario: Last run failed
- **WHEN** the last `auto` run logged an error
- **THEN** status shows that error line with its time

#### Scenario: JSON
- **WHEN** `[schedule]` is set and the user runs `themectl schedule status --json`
- **THEN** stdout is valid JSON with all five keys, `light` and `dark` each as `{ at, theme }`, `active` as `{ appearance, since }` and `next` as `{ appearance, at }`

#### Scenario: JSON without a job
- **WHEN** no job is registered and the user runs `themectl schedule status --json`
- **THEN** `registered` is false and `binary` is null

#### Scenario: JSON without a schedule
- **WHEN** `themectl.toml` has no `[schedule]` and the user runs `themectl schedule status --json`
- **THEN** `schedule` is null and the exit code is 0

### Requirement: Schedule enable
`themectl schedule enable` SHALL register a job for the current user that runs this themectl binary with `auto` at login and every 5 minutes, then start it once. It SHALL replace an existing themectl job. Without `[schedule]` it SHALL fail and show the settings to add. The job SHALL use launchd on macOS, Task Scheduler on Windows and a systemd user timer on Linux.

#### Scenario: Enable
- **WHEN** `[schedule]` is set and the user runs `themectl schedule enable`
- **THEN** the job is registered, `auto` is started once, and the output names the job and the binary path

#### Scenario: No schedule configured
- **WHEN** `themectl.toml` has no `[schedule]`
- **THEN** enable registers nothing and the message shows an example `[schedule]`

#### Scenario: Enable again after an upgrade
- **WHEN** a job exists and the user runs `themectl schedule enable` from a new binary path
- **THEN** the job runs the new path

### Requirement: Schedule disable
`themectl schedule disable` SHALL remove the themectl job and its files. It SHALL succeed with a message when no job exists. It SHALL NOT change `[schedule]` or the current theme.

#### Scenario: Remove
- **WHEN** a job is registered and the user runs `themectl schedule disable`
- **THEN** the job is gone and the current theme stays

#### Scenario: Nothing registered
- **WHEN** no job exists
- **THEN** the command says so and exits 0
