# Tasks

## 1. Parallel function

- [x] 1.1 Add a private function in `src/core/install.rs` that runs jobs in chunks of 8 inside `std::thread::scope` (results in input order, a job panic reaches the caller). Verify with unit tests: output order equals input order, and a panic is passed on.
- [x] 1.2 Add unit tests that prove the behavior without wall-time asserts: two jobs meet at a rendezvous with a timeout, and a counter of running jobs never passes the limit with more items than the limit. Verify with `cargo test`.

## 2. Stall limit for git network calls

- [x] 2.1 In `src/core/git.rs`, pass `-c http.lowSpeedLimit=1 -c http.lowSpeedTime=120` to the `git fetch` call, with the seconds as a constant and an inner function that takes them. The error text still names `fetch` and the url. Verify the existing git and install tests pass.
- [x] 2.2 Add a test with a `TcpListener` on `127.0.0.1` that never answers, fetched over `http://` with a 2 s limit: it fails within a few seconds, the message names the url, a second fetch into the same clone from a working remote succeeds, and the clone folder can be removed. Verify on Ubuntu, macOS and Windows in CI.

## 3. Parallel update and sync

- [x] 3.1 Restructure `core::install::update` into the three phases of the design: `ready()` for all entries, one `waited` around the parallel function from 1.1 with `git::fetch`, then in-order manifest check, checkout, lock save and report. Verify the existing update tests pass (`update_moves_to_new_commit`, `update_refuses_breaking_plugins`, `update_and_sync_respect_local_changes`).
- [x] 3.2 Restructure `core::install::sync` into its phases from the design: a missing folder gets a job without `ready()`, a clone at the pinned commit gets none, the whole network closure runs in phase 2 and folder removal on failure is kept. Verify the existing sync tests pass.
- [x] 3.3 Wait titles: the entry name for one job, `Checking N entries` and `Installing N entries` for several, no wait call for zero jobs. Verify with a test that records titles.
- [x] 3.4 Rewrite `update_and_sync_report_each_entry_and_wait_only_for_the_network` for the new sync title; keep the check that the lock on disk pins the new commit when `on_report` runs. Verify with `cargo test`.
- [x] 3.5 Add tests: all discard prompts happen before the first wait and in lock order; a declined entry gets no fetch; with one unreachable `file://` remote among three entries the other two move, the reports are in lock order and one is `Failed`; `sync` leaves no folder for a failed missing entry. Verify with `cargo test`.
- [x] 3.6 Update `README.md` (update and sync): entries are fetched in parallel, a fetch stops when no data arrives for 120 s. Verify the text against the `network-access` delta spec and `user-facing-copy`.
- [x] 3.7 Update `AGENTS.md`: add the convention "a command that connects to an outside resource follows `openspec/specs/network-access/spec.md`", and in technical decisions the git stall limit and the parallel limit. Verify the file names the same values as the code.

## 4. Integration checks

- [x] 4.1 Run `mise run check` and verify it passes locally.
- [x] 4.2 Manual check with several installed entries: time `themectl update` before and after the change, confirm one spinner with the entry count, result lines in lock order, and unchanged output with stderr redirected (`themectl update 2> err.txt` writes no control characters).
- [x] 4.3 Manual check of Ctrl-C during the parallel fetch on Windows: the command stops, no `git` process stays, and the next `themectl update` starts at once.
- [x] 4.4 Run `openspec validate parallel-update-sync --strict` and verify it passes.

## Workflow follow-up

- Review the code in an independent subagent with the `subagent-code-review` skill and fix its findings.
- Commit, push and wait for CI on Ubuntu, macOS and Windows.
- Archive the change with `/opsx:archive`.
