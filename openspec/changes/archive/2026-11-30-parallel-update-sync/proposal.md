# Proposal

## Why

`themectl update` and `themectl sync` handle git entries one after another.
Each entry costs one network round trip (about 1.4 s to GitHub, measured on
one machine), so the wait grows with every installed theme and plugin. A
`git` fetch also has no timeout: a dead connection can hang the command
forever. There is no shared rule for how themectl talks to outside resources.

## What Changes

- `update` and `sync` fetch their git entries in parallel, at most 8 at
  once. The total wait is close to the slowest entry, not the sum.
- Local checks and the "discard local changes" prompt for all entries come
  first, before any network work starts.
- Result lines are printed after the parallel fetch, still in lock file
  order and with the same text. They no longer appear one by one while
  later entries are still fetching.
- Every `git` network call (`install`, `update`, `sync`) stops when no data
  arrives for 120 s. The entry is reported as failed and the other entries
  continue. A slow download that still moves is not stopped.
- The activity indicator names the number of entries when several are
  fetched at once.
- A new `network-access` spec holds the rules for outside connections:
  timeouts, parallel work, failure isolation, order of prompts and results.

Not changing: no async runtime, no new crate, the `search` timeout (20 s),
plugin asset downloads, the lock file format, exit codes.

## Capabilities

### New Capabilities
- `network-access`: how themectl connects to outside resources: time
  limits, parallel work on independent items, and what one failed item
  means for the others.

### Modified Capabilities
- `operation-feedback`: "Results appear per item" no longer requires a
  result line before work on the next item starts. "Activity during long
  waits" covers one indicator for several entries.

## Impact

- Code: `src/core/install.rs` (`update`, `sync`), `src/core/git.rs` (stall
  limit on `fetch`), `src/core/install_tests.rs`.
- Dependencies: none added or changed.
- Platforms: the same on macOS, Linux and Windows. The stall limit is a
  `git` setting, so no platform code is needed.
- Docs: `README.md` (update and sync), `AGENTS.md` (convention and
  technical decision).
