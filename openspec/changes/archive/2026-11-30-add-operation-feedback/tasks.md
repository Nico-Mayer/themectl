# Tasks

## 1. Feedback helper

- [x] 1.1 Add `src/cli/feedback.rs` with `wait(title, work)` as in design decision 1 (stderr terminal check, 200 ms delay, own ASCII frames, erase at the end, write errors ignored, panics passed on). Verify with unit tests: the threaded path returns the value of fast work, and a panic in the work reaches the caller.
- [x] 1.2 Add the shared spinner-line mutex and the stderr log writer from design decision 7, and use the writer for the stderr layer in `init_logging` (`src/main.rs`). Verify with a unit test that the writer puts `\r`, spaces and `\r` before the bytes when a line is set and writes only the bytes when none is set.
- [x] 1.3 Check by hand that `themectl list -v` and a failing command still print their log lines and errors as before.

## 2. Update and sync

- [x] 2.1 Add the `Wait` and `OnReport` callbacks to `core::install::update` and `sync` as in design decision 2: `wait` around the network part of one entry only, `on_report` after each report, `ready()` outside `wait`. Update the call sites in `src/core/install_tests.rs`. Verify with a new test that `on_report` is called once per entry, in order, and that a recording `wait` is not called for an entry that `ready()` skips.
- [x] 2.2 Save the lock in `update` right after `set_commit`, before `on_report` (design decision 4). Verify with a test whose `on_report` reads `themectl.lock` from disk and finds the new commit of the entry it reports.
- [x] 2.3 Make `git_entries` `pub(crate)` and split `print_reports` in `src/cli/install.rs` into a one-line formatter and the exit-code logic; print each line from `on_report` with the width computed before the loop. Verify that the existing `update` and `sync` tests in `tests/install_cli.rs` pass with unchanged stdout.
- [x] 2.4 Pass `feedback::wait` with the titles `Checking <kind> <name>` (update) and `Installing <kind> <name>` (sync). Verify by hand in a terminal on Windows and on macOS or Linux, with two or more git entries: a spinner shows per slow entry, each line appears when its entry finishes, and the discard prompt opens without a spinner on a clone with local changes.

## 3. Install, search, set and doctor

- [x] 3.1 Add `Wait` to `core::install::install` and wrap `git::fetch_into` in `install_git` with the title `Downloading <repository name>` from `name_from_url`. Verify that `tests/install_cli.rs` passes, and by hand that the trust prompt opens after the spinner is gone.
- [x] 3.2 Wrap both GitHub requests of `search` in one `wait` with the title `Searching GitHub`. Verify by hand with `themectl search nord` in a terminal and with `themectl search nord 2> err.txt` that `err.txt` has no control characters.
- [x] 3.3 Wrap `apply::apply` in `App::run` (`src/cli/theme.rs`) with the title `Applying <theme id>`; leave `auto` in `src/cli/schedule.rs` unwrapped. Verify that `tests/core_cli.rs` and `tests/schedule_cli.rs` pass, and by hand that a fast `themectl set` shows no spinner and a plugin with a slow hook shows one.
- [x] 3.4 Wrap the plugin diagnosis in `src/cli/doctor.rs` with the title `Checking plugins`. Verify that `themectl doctor --json | jq .` still parses and the doctor tests pass.
- [x] 3.5 Check by hand on Windows and on macOS or Linux that a plugin warning logged during a slow `set -v` appears on its own line while the spinner runs.

## 4. Docs and conventions

- [x] 4.1 Add a short note to `README.md` near the `update` and `sync` lines: progress shows on stderr in a terminal, and output for scripts does not change. Verify by reading the rendered section.
- [x] 4.2 Add a line under Conventions in `AGENTS.md`: a command that waits on the network or on plugin code follows `openspec/specs/operation-feedback/spec.md`. Verify the path matches the capability name.

## 5. Integration checks

- [x] 5.1 Run `mise run check` and verify that all hk checks and tests pass.
- [x] 5.2 On Windows and on macOS or Linux, run `themectl update` in a terminal and press Ctrl-C during a spinner. Verify the cursor is visible, the exit code is not zero, and the next `themectl update` starts without the "Waiting for another themectl" message.
- [x] 5.3 On Windows and on macOS or Linux, run `themectl install <plugin url>` with a download slow enough to show the spinner, then press Ctrl-C at the trust prompt. Verify it prints "Nothing was installed." as it does before the change.
- [x] 5.4 Run `themectl update > out.txt 2> err.txt` and verify that `out.txt` holds the same lines as before the change and `err.txt` holds no spinner frames.

## Workflow follow-up

- Review the code with the `subagent-code-review` skill and fix its findings.
- Commit, push and wait for CI on Ubuntu, macOS and Windows.
- Archive the change with `/opsx:archive`.
