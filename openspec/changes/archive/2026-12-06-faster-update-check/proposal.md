# Proposal

## Why

`themectl update` takes about 9 s or more for 16 entries on Windows, even
when nothing changed. Each entry gets a full `git fetch`, which takes about
4 s over SSH and about 1.5 s over HTTPS when nothing is new. Fetches also
run in fixed batches of 8, so the second batch waits for the slowest fetch
of the first. Asking the remote only for the commit of `HEAD`
(`git ls-remote`) takes about 1.5 s over SSH and 0.36 s over HTTPS, and the
lock already holds the commit to compare with. The spinner also shows only
"Checking 16 entries", so a slow entry is invisible.

## What Changes

- `update` works in two steps. First it asks every remote for the commit
  of `HEAD`, in parallel. An entry whose remote commit, lock commit and
  clone `HEAD` match is up to date: no fetch, no local changes check.
  Only the other entries get the local changes check, the prompts and a
  fetch.
- A clone with local changes and no new commit is reported as up to date
  without a prompt. Today it is prompted or skipped.
- Parallel network steps in `update` and `sync` use a rolling queue: a new
  step starts as soon as one ends, still at most 8 at once.
- The activity indicator for several items shows how many are done and the
  oldest item still running, for example `Checking 11/16  plugin zed`.
  It still uses our own `cli::feedback::wait`; no new crate.
- `sync` gets the rolling queue and the new indicator. Like `update`, it
  asks about local changes only for clones it would move.
- The user's git config (for example `url.<base>.insteadOf`) is still
  used as it is.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `package-install`: update checks the remote commit first and fetches
  only entries that change; local changes are checked only for those.
  Sync checks local changes only for clones not at the pinned commit.
- `network-access`: prompts come before the first fetch, not before the
  first network step; parallel steps start as soon as a slot is free.
- `operation-feedback`: the indicator for several items shows the done
  count, the total and the oldest running item.

## Impact

- Code: `src/core/install.rs` (update flow, rolling queue, progress
  status), `src/core/git.rs` (`ls-remote` helper),
  `src/cli/feedback.rs` (title read again on every frame),
  `src/cli/install.rs`, tests in `src/core/install_tests.rs`.
- Docs: `README.md` (update and sync section).
- No new crates. No change to `themectl.lock` or the command line.
- All three OSes; the slowness was measured on Windows, where each git
  process also costs about 30 ms.
