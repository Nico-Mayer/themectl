# Design

## Context

See proposal.md for the motivation. What shapes the approach:

- `core::install::update` and `sync` loop over git entries, collect
  `Report`s in a `Vec` and return it; `cli::install::print_reports` prints
  the table afterwards. `update` saves the lock once, after the loop.
- The "discard local changes?" prompt is called from inside that loop
  (`ready()`), and the trust prompt of `install` comes after the download.
- `set` and `doctor` run all plugins in parallel through
  `target::in_parallel`, one thread per plugin, and return when all are
  done.
- Logs go to stderr through a `tracing` fmt layer (`init_logging` in
  `src/main.rs`). Plugin `console` output becomes `tracing::info!` or
  `tracing::warn!` on the plugin threads.
- `core` does not draw UI today. Prompts reach it as callbacks (`Trust`,
  `ConfirmDiscard`).
- `themectl auto` must print nothing when it succeeds
  (`theme-schedule` spec).

## Goals / Non-Goals

**Goals:**

- One helper that every waiting step uses, so the terminal check, the
  delay and the log handling are written once.
- `core` stays free of terminal code.
- Same behavior on macOS, Linux and Windows.
- Ctrl-C keeps working as it does today, also at prompts.

**Non-Goals:**

- Fetching entries in parallel. That is about speed, not feedback.
- Result lines per plugin in `set` while plugins still run.
- A progress bar or download percentage.
- A `--quiet` or `--no-progress` flag. Redirecting stderr already turns the
  spinner off.
- A spinner for `auto`: it is the schedule job's command and prints
  nothing on success.
- A spinner for `plugin check`, `schedule` and `uninstall`: they do not
  wait on the network or on plugin hooks. They run short local programs
  (`git status`, `launchctl`, `schtasks`, `systemctl`).

## Decisions

### 1. One helper that draws its own spinner: `cli::feedback::wait`

```rust
pub fn wait<T: Send>(title: &str, work: impl FnOnce() -> T + Send) -> T
```

- stderr is not a terminal: call `work()` on the current thread and return.
- Otherwise: start `work` on a scoped thread and wait on a channel with
  `recv_timeout`. The first timeout is `DELAY` (200 ms). When the work is
  done in time, nothing was drawn. After that, each timeout of 100 ms
  draws the next frame as `\r<frame> <title>` on stderr. When the work is
  done, the line is erased with `\r`, spaces and `\r`.
- Frames are the ASCII characters `| / - \`. No color, no cursor hiding.
- Write errors on stderr are ignored. Feedback must never fail a command.
- A panic in `work` is passed on with `std::panic::resume_unwind`.

Alternative: `demand::Spinner`. Rejected after reading its source
(2.4.3):

- It hides the cursor. On Windows its Ctrl-C handler is an empty stub, so
  Ctrl-C would leave the cursor hidden.
- On Unix it installs a handler that calls `process::exit(130)` and never
  removes it. A later `demand::Confirm` reuses that handler, so Ctrl-C at
  the trust or discard prompt would exit the process instead of answering
  "no" as it does today.
- It draws the first frame at once, so the delay needs a wrapper thread
  anyway. With that thread in place, drawing the frame is a few more
  lines.

Alternative: `indicatif`. It has a delay and log integration, but it is a
new crate for about 30 lines of code.

The terminal check is on stderr only. `output::interactive()` stays as it
is: it answers a different question (can a person answer a prompt).

### 2. `core::install` gets two callbacks

```rust
pub type Wait<'a> = &'a dyn Fn(&str, &mut (dyn FnMut() + Send));
pub type OnReport<'a> = &'a mut dyn FnMut(&Report);
```

- `update` and `sync` call `wait(title, ...)` around the network part of
  one entry only (`update_one`; in `sync` the `fetch_into` or
  `fetch` + `checkout` branch) and call `on_report` right after they push
  each `Report`. `ready()` with its prompt stays outside `wait`.
- `install_git` calls `wait` around `git::fetch_into`. The trust prompt
  comes after it, as today.
- Both functions keep returning `Vec<Report>`. The CLI uses it for the
  empty message and the exit code; tests keep asserting on it.
- The CLI passes `|title, work| feedback::wait(title, work)`. Tests pass a
  closure that only calls `work`.
- The work closure stores its result in a captured `Option`, because a
  `dyn FnMut()` cannot return a generic value.

This follows the existing `Trust` and `ConfirmDiscard` pattern.

Alternative: call `feedback::wait` from `core` directly. Less churn in
the tests, but `core` would depend on `cli`, and `cargo test` in a
terminal would draw spinners.

Alternative: move the loop into `cli` and call one `core` function per
entry. Rejected: saving the lock and choosing the entries would move into
the CLI layer.

### 3. Streaming keeps the table layout

`print_reports` splits into a function that formats one line and the loop
that decides the exit code. The label width must be known before the first
line, so `git_entries` becomes `pub(crate)` and the CLI computes the width
from the same selection before it calls `update` or `sync`. An unknown
name still fails once, in that first call.

### 4. `update` saves the lock after each moved entry

Today the lock is saved once after the loop. With lines per entry, a run
stopped with Ctrl-C would already have told the user that an entry moved
while `themectl.lock` still pins the old commit. `update` now saves the
lock right after `set_commit`, before `on_report`. A failed save ends the
run with the same error as today.

### 5. Spinner titles

Titles follow `user-facing-copy`: sentence case, action plus object, no
period.

| Step | Title |
|---|---|
| `update` entry | `Checking theme nord` |
| `sync` entry | `Installing plugin ghostty` |
| `install` | `Downloading nord` (repository name from `name_from_url`) |
| `search` | `Searching GitHub` |
| `set`, `refresh`, `wallpaper` | `Applying catppuccin/mocha` |
| `doctor` | `Checking plugins` |

### 6. Where `set`, `search` and `doctor` wrap

- `App::run` in `src/cli/theme.rs` wraps the whole `apply::apply` call.
  This covers `set`, `refresh` and `wallpaper`. The warnings that `apply`
  logs before the plugins start are written in the first milliseconds,
  before the delay ends, so they never meet a spinner. `auto` calls
  `apply::apply` itself and is not wrapped.
- `search` wraps the loop of both GitHub requests in one `wait`.
- `doctor` wraps the call that diagnoses the plugins.

### 7. Log lines during a spinner

`feedback` holds a `static Mutex<Option<String>>` with the spinner line
that is on screen (`None` when there is none). The spinner takes the
mutex for each draw and for the final erase. `init_logging` gives the
stderr layer a writer from `feedback` instead of `std::io::stderr`. That
writer takes the same mutex, erases the line when one is set (`\r`,
spaces, `\r`), then writes the log bytes. The spinner redraws on its next
frame.

One mutex for both means a log line and a frame can never interleave.

Alternative: accept mixed lines. Rejected: `-v` on `set` logs many plugin
lines, and each would start with a spinner frame.

### 8. Ctrl-C

No handler is installed and the cursor is never hidden, so Ctrl-C keeps
the default behavior of each OS during a wait and today's behavior at
prompts.

- The install lock is an OS file lock (`lock::hold`); the OS frees it when
  the process ends.
- The `TempDir` of an interrupted `install` stays, as today, and
  `temp_dir()` removes `.tmp` at the start of the next install.
- The child `git` gets the same Ctrl-C from the terminal on all three
  platforms.
- The spinner text can stay on the last line. The shell prints its prompt
  on a new line.

## Risks / Trade-offs

- [The two `eprintln!` calls in `src/plugin/api/fs.rs` do not go through
  the log writer, so their line can share a row with a spinner frame] →
  Accepted and kept out of the spec, which promises clean lines for log
  lines only. They are rare.
- [A title longer than the terminal width wraps, and the erase clears
  only one row] → Titles are short names and theme ids. Accepted.
- [Work now runs on a second thread when stderr is a terminal] → The
  wrapped code already runs git, HTTP and plugins without thread-bound
  state, and plugins already run on their own threads.
- [Terminal and non-terminal runs take different paths, and tests have no
  terminal] → Unit tests call the threaded path directly. The drawn
  spinner is checked by hand on Windows and on macOS or Linux.
- [Saving the lock per moved entry writes the file more often] → One
  small file per changed entry. Accepted.

## Migration Plan

No migration. The change only adds output on stderr for terminals and
moves the moment when stdout lines appear. Rollback is a revert.
