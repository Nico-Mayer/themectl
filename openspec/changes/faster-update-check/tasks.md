# Tasks

## 1. Rolling queue

- [x] 1.1 Change `in_parallel` in `src/core/install.rs` to the rolling queue of design decision 3 (workers take the next index from an `AtomicUsize`, results back in job order, a panic is passed on). Verify the existing `in_parallel_*` tests pass, and add a test with limit 2 where job 0 waits (with a timeout) until job 2 has finished, which only works when job 2 starts while job 0 still runs.

## 2. Progress and live spinner title

- [x] 2.1 Add `Progress` (design decision 4) with `start`, `finish` and `title`. Verify with unit tests: one job gives `Checking theme nord`; several jobs give `Checking 0/3` before any start, `Checking 1/3  theme b` when job 0 is done and jobs 1 and 2 run, and the lowest running index is named.
- [x] 2.2 In one step, so the crate builds: change the `Wait` type to take a title function, make `fetch_all` create a `Progress` and call `start` and `finish` around each job, pass a fixed title for install's download, change `feedback::wait` and `spin` in `src/cli/feedback.rs` to call the title function on every frame, and adapt `src/cli/install.rs` and the test `wait` helpers. Verify all existing install, update, sync and feedback tests pass, and add a feedback test where the title changes during slow work and the line is empty after it ends.
- [x] 2.3 Manual check in a terminal on Windows: during `themectl update` the counter rises and the named entry changes while the wait runs. Verify by watching one run.

## 3. Two-step update

- [x] 3.1 Add `git::remote_head(dir, url)` (design decision 2: `git ls-remote url HEAD`, same stall settings as `fetch`, takes the line whose ref is exactly `HEAD`, fails when there is none). Verify with tests in `src/core/git.rs`: it returns the remote's newest commit, it fails with the url for a missing `file://` remote, and it stops with the stall limit against a silent `TcpListener`.
- [x] 3.2 Restructure `core::install::update` into the phases of design decision 1: local checks, "Checking" wait with `remote_head` and clone `HEAD`, `ready()` and prompts for changed entries only, "Updating" wait with the fetch, then in-order apply. Verify `update_moves_to_new_commit`, `update_refuses_breaking_plugins` and `one_unreachable_remote_does_not_stop_the_others` pass.
- [x] 3.3 Update tests for the new flow: `update_and_sync_respect_local_changes` (edited clone with a new commit is skipped or moved; edited clone with nothing new is `UpToDate` without a `confirm` call and keeps its file), `update_asks_for_every_clone_before_the_network` (prompts come after "Checking" and before "Updating", unchanged clones are not asked, also for `Some("a")`), `update_and_sync_report_each_entry_and_wait_only_for_the_network` (titles of both waits). Verify with `cargo test`.
- [x] 3.4 Add tests: an up-to-date entry gets no fetch (its `FETCH_HEAD` file does not change), no "Updating" wait happens when nothing changed, and a clone checked out at another commit than the pinned one is moved back. Verify with `cargo test`.
- [x] 3.5 Update `README.md` (update and sync): `update` first asks each remote for its newest commit and fetches only entries that changed; local changes are only asked about when an entry would change; the spinner shows done and total entries and the oldest running one. Verify the text against the delta specs and `user-facing-copy`.
- [x] 3.6 Update `AGENTS.md` technical decisions: git also runs `ls-remote ... HEAD`, and `update` and `sync` use a rolling queue of at most 8. Verify the file names the same commands and limit as the code.

## 4. Sync

- [x] 4.1 In `core::install::sync`, read `HEAD` before `ready()` for an existing clone with `.git` (design decision 5): at the pinned commit it is `UpToDate` without `git status` or a prompt. Verify with a test: an edited clone at its pinned commit gives `UpToDate` without a `confirm` call and keeps its file, and an edited clone at another commit is still asked.
- [x] 4.2 Check that `sync` uses the rolling queue and `Progress` through `fetch_all`. Verify `sync_new_machine_and_moved_lock` and the sync parts of the other tests pass, and the recorded title for several entries starts with `Installing 0/`.

## 5. Integration checks

- [ ] 5.1 Run `mise run check` and verify it passes locally; push and verify CI passes on Ubuntu, macOS and Windows.
- [x] 5.2 Manual check on Windows with the 16 installed entries: time `themectl update` with nothing new before and after the change (`hyperfine -r 3 "themectl update"`), and confirm the result lines and their order are unchanged.
- [x] 5.3 Manual check: `themectl update 2> err.txt` writes no control characters, and Ctrl-C during the "Checking" wait stops the command, leaves no `git` process and the next run starts at once.
- [x] 5.4 Run `openspec validate faster-update-check --strict` and verify it passes.

## Workflow follow-up

- Review the code with the `subagent-code-review` skill after apply.
- Archive the change with `/opsx:archive` after CI passes.
