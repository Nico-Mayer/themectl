# Proposal

## Why

Users want a light theme by day and a dark theme by night without running
`themectl set` twice a day. themectl has no daemon, so the switch needs a
command an OS timer can run and a way to register that timer.

## What Changes

- `[schedule]` in `themectl.toml` with `light` and `dark` slots, each
  `{ at = "HH:MM", theme }`. `theme` is a theme id, `random` (matching the
  slot's appearance) or a list of ids. The settings schema describes it.
- `themectl auto`: applies the theme of the active slot once per slot
  start, so a manual `set` stays until the next slot. Silent on success,
  errors go to `<data>/auto.log`, exit code 1 on failure.
- `state.toml` also records the start time of the last slot `auto`
  applied.
- `themectl schedule install | uninstall | status`: registers a job that
  runs `themectl auto` every 5 minutes and at login, through launchd
  (macOS), Task Scheduler (Windows) or a systemd user timer (Linux), and
  shows whether it is registered, the active slot and the last error.

Out of scope: sunrise and sunset, following the OS appearance live,
carrying `THEMECTL_*_DIR` overrides from the shell into the job.

## Capabilities

### New Capabilities

- `theme-schedule`: the `[schedule]` settings, `auto`, and the
  `schedule install | uninstall | status` commands.

### Modified Capabilities

- `config-layout`: `themectl.toml` may hold `[schedule]`; `state.toml`
  records the last applied slot start.

## Impact

- New `src/core/schedule.rs` (settings, slot logic), `src/cli/schedule.rs`
  (`auto`, `schedule ...`) and one module per OS job; changes to
  `Settings`, `State`, `apply::apply` (keep other state fields), the
  settings schema, logging setup and `main.rs`.
- New dependency `jiff` for the local time zone and DST.
- Platform-specific job code for macOS, Windows and Linux. Windows starts
  the job through `conhost.exe --headless` so no window opens. macOS needs
  the Automation permission for System Events in the background.
- Docs: README section on the schedule.
