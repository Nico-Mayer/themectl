# Design

## Context

See `proposal.md` for the motivation.

Current state:

- `core::install::update` and `sync` loop over the git entries. Per entry:
  `ready()` (folder checks, `git status`, maybe a prompt), then one
  `waited(...)` around the network work, then a report line.
- `core::git::fetch` is the only git call that uses the network. It has no
  time limit.
- themectl accepts only `https://` and `file://` urls
  (`core::install::install`), so HTTP is the only network transport.
- `cli::feedback::wait` runs the work on a scoped thread and draws the
  spinner on the calling thread. Result lines are printed outside of it.
- Project rules: sync code, no async runtime, std before a new crate.

## Goals / Non-Goals

**Goals:**

- Fetches of `update` and `sync` overlap, at most 8 at once.
- A `git` fetch that gets no data for 120 s ends by itself.
- The lock file and the clones are never in a worse state than today when
  a run is stopped.

**Non-Goals:**

- An async runtime or a new crate.
- A hard total limit that kills `git`. See the decision below.
- A progress counter in the spinner (`3 of 7`) or result lines that appear
  while other entries still fetch. Both need the spinner and stdout to
  share one line; the gain is small once the wait is a few seconds.
- A cheaper check with `git ls-remote`. It saves little next to running in
  parallel and adds a second code path.
- Parallel work in `install`, `search` or plugin asset downloads. Each
  handles one item.

## Decisions

### Three phases in `update` and `sync`

```
phase 1  calling thread, in lock order   local checks, prompt
phase 2  inside one wait(), parallel      network work for all ready entries
phase 3  calling thread, in lock order   apply, save lock, report line
```

- `update`: phase 1 is `ready()` for every entry. Phase 2 runs only
  `git::fetch` and returns the new commit. Phase 3 does what `update_one`
  does after the fetch: compare, plugin manifest check, `checkout`,
  `set_commit`, `lock.save`, report.
- `sync`: phase 1 differs from `update`. A missing folder gets a job
  without `ready()` (`ready()` would report it as skipped). An existing
  clone goes through `ready()` and a local `git::head`; at the pinned
  commit it is up to date and gets no job. Phase 2 runs the whole network
  closure of today (`fetch_into`, or `fetch` + `checkout`), because `sync`
  never writes the lock. Phase 3 only builds the reports. Removing a
  half-made folder after a failure stays in the job.
- Entries that phase 1 rejects (skipped, not a clone) keep their place in
  the result order and get no job.

Why checkout stays in phase 3 for `update`: a checkout in phase 2 would
move many clones ahead of the lock before the first lock save. Stopping the
run in that window leaves clones and lock apart. Today that window is one
checkout wide; it stays that way.

Alternative: a worker thread per entry that also prints its line. Rejected:
prompts and `&mut Lock` would need locking, and lines would interleave with
the spinner.

### Parallel work in chunks on std

A private function in `core::install`: `jobs.chunks(8)` inside
`std::thread::scope`, one thread per job of the chunk, joined in order. The
output order equals the input order, and a panic in a job reaches the
caller. The limit `8` is a constant.

With more than 8 jobs each chunk waits for its slowest job. That is
accepted: it only matters for large installs.

Alternatives: a worker pool with a shared index in its own module (faster
past 8 jobs, but more code than the problem needs); one thread per entry
without a limit (rejected: `sync` on a new machine can have many entries,
and each fetch is several processes).

### One wait around phase 2

`Wait` keeps its type. Phase 2 is one `waited(...)` call:

- one job: the title of today (`Checking theme nord`, `Installing plugin
  zed`), so single-entry runs look the same.
- several jobs: `Checking 7 entries`, `Installing 3 entries`.
- no job: `wait` is not called.

The titles are built in `core::install`; the CLI layer does not change.

### Stall limit through git settings

`git::fetch` passes two settings to its `git fetch` call:

```
git -C <dir> -c http.lowSpeedLimit=1 -c http.lowSpeedTime=120 fetch ...
```

`git` then ends by itself when less than 1 byte per second arrives for
120 s. It cleans up its own lock files and helper processes, and its error
names the url and the limit, so themectl only adds the existing
`cannot fetch <rev> from <url>` context.

- The value is a constant; an inner function takes the seconds so a test
  can use 2.
- The settings go before the subcommand, so the code that builds the error
  text from `args[0]` must still name `fetch`.
- `install`, `update` and `sync` all get the limit, because all use
  `git::fetch`. `file://` urls ignore it.

Measured in the spec review on Windows (git 2.56.1): against a local server
that accepts the connection and sends nothing, a 2 s limit ended `git` with
exit code 128 after 2.3 s, with no process and no `*.lock` file left.

Alternative: a hard 120 s deadline where themectl kills `git`. First
chosen, then replaced after the review:

- It needs a spawn-and-poll path, and a Job Object with unsafe FFI on
  Windows, where `git` on `PATH` is a chain of four processes and a kill of
  the first one leaves the others and blocks folder removal.
- A kill in the middle of a download skips git's cleanup and may leave a
  lock file in the clone.
- It stops slow downloads that still move.

What the stall limit does not give: a fixed upper limit for the whole
call. The user chose the stall limit knowing this.

### Tests

- Parallel function: two jobs meet at a rendezvous with a timeout (fails
  when jobs run one after another); a counter of running jobs never passes
  the limit; output order equals input order.
- `core::git`: a `TcpListener` on `127.0.0.1` that never answers, fetched
  as `http://127.0.0.1:<port>/x` with a 2 s limit. It must fail within a
  few seconds, a second fetch into the same clone from a working remote
  must succeed, and the clone folder must be removable. Runs on all three
  OSes in CI.
- `core::install_tests`: the test
  `update_and_sync_report_each_entry_and_wait_only_for_the_network` is
  rewritten for the new sync title; its check "lock saved before the
  report" stays. New: prompts happen before the first wait; one unreachable
  `file://` remote does not stop the other entries.

## Risks / Trade-offs

- [Result lines appear later than today when one entry is slow] → Total
  time is still shorter. The spinner names the count. A counter can be
  added later (non-goal now).
- [The stall limit was measured only on Windows] → The `core::git` test
  runs on Ubuntu, macOS and Windows in CI.
- [A connection that never opens is not covered by the stall limit, or
  not within 120 s] → Not measured. The connect step is bounded by the OS
  and curl. If CI or a manual check shows a longer hang, a hard limit can
  be added in a later change.
- [8 parallel fetches against one host hit a rate limit] → Anonymous git
  over https is not counted like the REST API; 8 is low. The limit is one
  constant.
- [Tests that depend on timing are flaky on CI] → No test asserts a
  speedup in wall time. Parallelism is proven by the rendezvous test. The
  stall test only asserts an upper bound with a wide margin.

## Migration Plan

No data migration. The lock file format and the commands do not change.
Rollback is a revert of the change.
