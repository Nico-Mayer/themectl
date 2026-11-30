# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Schedule install
**Reason**: `install` only means themes and plugins now; the job command is `schedule enable`.
**Migration**: Run `themectl schedule enable`. A job that is already registered keeps working.

### Requirement: Schedule uninstall
**Reason**: `uninstall` only means themes and plugins now; the job command is `schedule disable`.
**Migration**: Run `themectl schedule disable`.
