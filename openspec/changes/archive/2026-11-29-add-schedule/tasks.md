# Tasks

## 1. Settings and state

- [x] 1.1 Add `jiff` to `Cargo.toml` and the crate list in `AGENTS.md`; verify `cargo build` on all three CI OSes
- [x] 1.2 Parse `[schedule]` into `Settings::schedule` (slots, strict `HH:MM`, theme id, `random` or list; errors name the key); verify unit tests for each scenario of "Schedule settings"
- [x] 1.3 Add `schedule` to the settings schema; verify a schema unit test and that `[schedule]` no longer appears as a plugin table
- [x] 1.4 Add `slot_start` to `State`; change `apply::apply` in `src/core/apply.rs` to load the state and update only `theme` and `wallpaper`; verify a state round-trip test and a test that `set` keeps `slot_start`

## 2. Slot logic and auto

- [x] 2.1 Pure `active_slot(now, schedule)` returning slot and start, and the "needs apply" check; verify unit tests for evening, after midnight, exactly at `at`, a DST gap and repeat day (Europe/Berlin), and a recorded start in the future
- [x] 2.2 Theme choice for id, `random` and list (skip unresolvable with a warning, avoid the current theme); verify unit tests against a test store
- [x] 2.3 `themectl auto` reusing the `set` flow and recording `slot_start`; for `auto`, a `tracing-subscriber` layer appends to `<data>/auto.log` (size cap) and `main` logs the command's error there; verify CLI tests: first run applies, second run does nothing, manual `set` is kept, no schedule exits 0 silently, unresolvable list exits 1 without recording, invalid `themectl.toml` writes the error to `auto.log`
- [x] 2.4 Make `auto` testable at a fixed time through a hidden `THEMECTL_NOW` override; verify the CLI tests in 2.3 use it and the flag is not in `--help`

## 3. Jobs

- [x] 3.1 Pure renderers for the launchd plist, the Task Scheduler XML and the systemd units; verify insta snapshots on every OS
- [ ] 3.2 macOS `install`, `uninstall`, `status` through `launchctl`; verify manually on a Mac: job registered, theme switches, Automation prompt names themectl, denied permission shows in `auto.log` and status
- [ ] 3.3 Windows `install`, `uninstall`, `status` through `schtasks`; verify manually on this machine: no window at a run, theme switches, uninstall removes the task
- [x] 3.4 Linux `install`, `uninstall`, `status` through `systemctl --user`; verify on Linux (WSL or VM) that the timer is enabled and runs `auto`
- [x] 3.5 `themectl schedule install | uninstall | status` commands with the copy from the spec (no schedule, stale binary, last error); verify CLI tests for the no-schedule message and status output without a job

## 4. Docs

- [x] 4.1 README section on the schedule: config example, `schedule install`, the 5-minute delay, manual `set` until the next slot, `auto.log`, the macOS permission prompt, reinstall after moving the binary; verify the example parses with a doc test or CLI test
- [x] 4.2 Run `mise run check` and push; verify CI is green on Ubuntu, macOS and Windows

## Workflow follow-up

- Code review in a subagent, then archive with `/opsx:archive`.
- Archived with 3.2 and 3.3 open: run the macOS check on a Mac, and a
  real theme switch through the Windows task once `[schedule]` is in the
  real config.
