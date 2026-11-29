# Tasks

## 1. API

- [x] 1.1 Add `touch(path)` in `src/plugin/api/fs.rs` with std only (Windows: `FILE_WRITE_ATTRIBUTES` and `FILE_FLAG_OPEN_REPARSE_POINT`; elsewhere a normal open), ignoring a missing path; rename `Tracker::touch` to `Tracker::record`; verify unit tests that first set an old mtime and then assert a newer one: regular file keeps its content, on Windows a symlink's own mtime moves while the target's stays (skip when symlinks cannot be created), missing path is no error and creates nothing
- [x] 1.2 Expose `fsTouch` in `src/plugin/api/mod.rs` (hook guard, path expansion, no tracker) and `fs.touch` in `themectl.js`; verify a host test where `apply` only touches a file and the outcome is `unchanged`
- [x] 1.3 Declare `touch(path: string): void` in `themectl.d.ts` with the Windows symlink note; verify the drift test passes and fails without the declaration

## 2. Docs and checks

- [x] 2.1 Document `fs.touch`, the feature check and the symlink behavior per platform in `docs/plugins.md`, and add `touch` to the `fs` list in `AGENTS.md` "Decided: plugin API"; verify both name the Windows symlink behavior
- [ ] 2.2 Run `mise run check`; verify it passes, then CI is green on all three OSes after push

## Workflow follow-up

- Code review in a subagent, then archive with `/opsx:archive`.
