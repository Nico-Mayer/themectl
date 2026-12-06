# Design

## Context

See proposal.md - Why. Today `core::install::update` works like this:

```
ready() per entry, one after another   git status (+ prompt)
fetch_all("Checking", ...)             git fetch --depth 1 url HEAD, batches of 8
per entry, in lock order               git rev-parse HEAD, manifest check,
                                       checkout, save lock, report
```

- `in_parallel` splits the jobs into chunks of 8 and joins each chunk
  before it starts the next one.
- `feedback::wait` takes a fixed title. `fetch_all` builds that title
  once ("Checking 16 entries").
- Measured on Windows for one GitHub repo: `fetch` with nothing new about
  4 s over SSH and 1.5 s over HTTPS; `ls-remote url HEAD` about 1.5 s over
  SSH and 0.36 s over HTTPS; `git status` or `rev-parse` about 30 ms.

The `parallel-update-sync` design listed as non-goals a cheaper check
with `ls-remote`, a progress counter in the spinner, and a worker pool
instead of chunks. Its reasons were that `ls-remote` "saves little next to
running in parallel" and that the gain is small "once the wait is a few
seconds". The measurements above show the wait is about 9 s for 16
entries, and a full fetch costs 3 to 4 times an `ls-remote`. So this
change reverses those three points. The result lines still print only
after a wait, as that design decided.

## Goals / Non-Goals

**Goals:**

- No fetch and no `git status` for an entry that has nothing new.
- No free slot while entries wait to start.
- An indicator that moves while a long wait runs.

**Non-Goals:**

- Overriding the user's git config, for example forcing HTTPS when
  `url.<base>.insteadOf` points to SSH.
- Checking remotes with `ureq` instead of git.
- Printing result lines before a wait ends.
- More than 8 parallel steps.
- Changes to `install` beyond the new `Wait` signature.

## Decisions

### 1. Update in five phases

```
1. local     per entry: folder exists? has .git?  (no git process)
2. check     rolling queue, "Checking":  git ls-remote url HEAD
                                         git rev-parse HEAD in the clone
             remote == pinned == clone HEAD  -->  UpToDate, done
3. ready     changed entries only, in lock order: git status, prompt
4. fetch     rolling queue, "Updating":  git fetch --depth 1 url HEAD
5. apply     in lock order: manifest check, checkout, save lock, report
```

- An entry is "changed" when the remote commit differs from the pinned
  commit, or the clone `HEAD` differs from the pinned commit. The second
  case keeps today's behavior: such a clone is moved to the remote commit.
- Phase 4 still fetches `HEAD`, not the commit from phase 2. Fetching by
  hash needs `uploadpack.allowReachableSHA1InWant` on some hosts, and a
  push between the phases only means the entry moves to a newer commit.
- A failed check (remote down, time limit, no `HEAD`) is reported as
  `Failed` and the entry skips phases 3 to 5.
- When phase 4 has no jobs, no wait is shown for it.

Alternative: run `git status` in the check job too, to keep everything
parallel. Rejected: the result is only needed for changed entries, and
the prompt must stay on the main thread anyway.

Alternative: compare only with the lock commit and skip `rev-parse`.
Rejected: a clone moved by hand would then never be fixed by `update`.
The `rev-parse` runs inside the parallel check job, so it costs almost
nothing.

### 2. `git::remote_head(dir, url)`

Runs `git ls-remote url HEAD` with the same `http.lowSpeedLimit` and
`http.lowSpeedTime` settings as `fetch`, in the clone folder through
`run`, so the `.git` guard and the repo variable cleanup apply. The
pattern `HEAD` also matches refs that end in `/HEAD`, so it takes the line
whose ref is exactly `HEAD`. No such line fails with "the remote has no
default branch". The user's git config is used as for `fetch`.

### 3. Rolling queue in `in_parallel`

`min(limit, jobs.len())` scoped worker threads take the next job index
from an `AtomicUsize` until the jobs run out. Each result is stored with
its index, and the output is sorted back to the order of `jobs`. A panic
in a job is passed on with `resume_unwind`, as today.

Alternative: one thread per job with a counting semaphore. Rejected:
more threads for the same effect.

### 4. Progress shared between jobs and the spinner

```rust
struct Progress {
    verb: &'static str,
    labels: Vec<String>,
    state: Mutex<(usize, BTreeSet<usize>)>, // done, running job indexes
}
```

- A job calls `start(i)` before its work and `finish(i)` after it.
- `title()` returns:
  - one job: `"{verb} {label}"`, as today;
  - several jobs: `"{verb} {done}/{total}"`, plus `"  {label}"` of the
    lowest running index. Jobs start in index order, so the lowest running
    index is the one that has run the longest.
- Example: `Checking 11/16  plugin zed`.

The `Wait` callback changes from a fixed `&str` to a title function:

```rust
pub type Wait<'a> = &'a dyn Fn(&dyn Fn() -> String, &mut (dyn FnMut() + Send));
```

`feedback::wait` calls the title function on every frame (every 100 ms)
on the waiting thread, while the work runs on the scoped thread. Only
`Progress` is shared between threads, so the title function needs no
`Sync` bound. A fixed
title (install's "Downloading nord") is a function that returns a copy
of the string.

Alternative: `demand::Spinner` or `indicatif`. Still rejected for the
reasons in the `add-operation-feedback` design (hidden cursor after
Ctrl-C on Windows, a global Ctrl-C handler that breaks later prompts, one
more crate for a few lines).

Alternative: show all running entries. Rejected: the line can be wider
than the terminal, and std cannot read the terminal width.

### 5. Sync

`sync` keeps its steps: local checks and prompts in lock order, then one
"Installing" wait. That wait now uses the rolling queue and `Progress`.

One local reorder keeps the "same rule as `update`" of the Sync
requirement: for an existing clone with `.git`, sync reads `HEAD` first.
A clone at the pinned commit is `UpToDate` without `git status` and
without a prompt, even with local changes. Only a clone that would move
goes through `ready()`. Today `ready()` runs first, so sync asks about an
edited clone it would not touch.

## Risks / Trade-offs

- [A changed entry now opens two connections (`ls-remote`, then
  `fetch`)] -> about 1.5 s more over SSH for that entry. Most runs have
  few or no changed entries, so the total still drops a lot.
- [A clone with local changes and nothing new is not reported as edited]
  -> the edits stay untouched, which is what the user wants; `update` only
  asks before it would discard them.
- [A host that does not advertise `HEAD` in `ls-remote`] -> the entry is
  reported as failed. The same host would also fail today's `fetch HEAD`.
- [The title function runs while jobs hold the mutex for a moment] ->
  `start` and `finish` hold it only to change a counter and a set.
- [Windows, macOS, Linux] -> no platform-specific code. Git and thread
  behavior is the same on all three; the slow case was measured on
  Windows.

## Migration Plan

None. No change to `themectl.lock` or the command line. Rollback is a
revert of the change.
