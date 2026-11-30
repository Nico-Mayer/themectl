# Proposal

## Why

`themectl update` fetches every git entry one after another and prints its
result table only when all are done, so the terminal stays silent for the
whole run. `sync`, `install`, `search`, `set` and `doctor` have the same
kind of silent wait. No spec says when feedback must appear, so the next
command with a slow step can repeat the problem.

## What Changes

- `update` and `sync` print the result line of each entry when that entry
  finishes, not all lines at the end. The text of the lines stays the same.
- A spinner with a short title shows on stderr while a command waits on the
  network or on plugin code:
  - `update`, `sync`: per entry, while git fetches
  - `install`: while the repository downloads, before the trust prompt
  - `search`: while GitHub answers
  - `set`, `refresh`, `wallpaper`: while plugins apply the theme
  - `doctor`: while plugins are checked
- The spinner shows only when stderr is a terminal and only when the step
  is still running after a short delay, so fast steps do not flicker.
- The spinner never draws while a prompt is open.
- Log lines written during a wait stay readable.
- stdout, JSON output and exit codes do not change. Ctrl-C works as today.
- `update` saves `themectl.lock` after each moved entry, so a printed
  result line is always true on disk.
- `auto` gets no spinner: the schedule job runs it, and it prints nothing
  when it succeeds.
- `AGENTS.md` gets a line under Conventions that points to the new spec, so
  new commands are checked against it.

`doctor` was not in the explored list of five commands. It is included
because it runs plugin code the same way `set` does, and one wrapped call
covers it.

## Capabilities

### New Capabilities

- `operation-feedback`: when a command must show that it is working, where
  that feedback is drawn, and what must stay unchanged for scripts.

### Modified Capabilities

None. `user-facing-copy` already covers how progress text reads; the new
spinner titles follow it. `package-install`, `package-discovery` and
`theme-cli` keep their requirements: only the moment of output changes.

## Impact

- Code: new `src/cli/feedback.rs`; `src/cli/install.rs`,
  `src/cli/search.rs`, `src/cli/theme.rs`, `src/cli/doctor.rs`,
  `src/core/install.rs` (callbacks for waiting and for reporting one
  entry), `src/main.rs` (log writer).
- Dependencies: none added. The spinner is drawn with std only; see
  design.md for why `demand::Spinner` does not fit.
- Platforms: macOS, Linux and Windows behave the same.
- Docs: `README.md` (short note), `AGENTS.md` (convention line).
- Tests: `src/core/install_tests.rs` call sites change; the CLI tests run
  without a terminal, so they see no spinner.
