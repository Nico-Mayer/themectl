# Tasks

## 1. Setup

- [x] 1.1 Add `clap`, `anyhow`, `thiserror`, `tracing`, `tracing-subscriber`, `serde`, `toml`, `toml_edit`, `jsonc-parser` (`cst`), `rquickjs` 0.15 (`loader`, `macro`), `ureq`, `etcetera`, `which`, `sha2` and dev `tempfile`, `insta`, `assert_cmd` to `Cargo.toml`; verify `mise run check` passes
- [x] 1.2 Create the `src/plugin/` module layout from design.md, a `tracing-subscriber` setup in `main`, and a clap `plugin check <dir>` stub; verify `cargo run -- plugin check --help` prints help
- [x] 1.3 Run CI on `ubuntu-latest`, `macos-latest` and `windows-latest` in `.github/workflows/ci.yml`; verify all three jobs pass on a pushed branch

## 2. Manifest

- [x] 2.1 Parse and validate `plugin.toml`: required fields, `platforms`, `palette`, name pattern, reserved names, supported `api`, unknown keys ignored at runtime; verify with unit tests for each plugin-manifest scenario
- [x] 2.2 Validate the plugin layout and optional schema files as JSON; verify with tests using `tempfile` fixtures for missing `index.js` and invalid `theme.schema.json`

## 3. Target traits and lifecycle

- [x] 3.1 Add `Target`, `Hooks`, `Ctx` and `Outcome` and implement `run_all` with platform filter (debug log only), enable list, palette `"never"` switch, hook order, auto-reset, unhealthy skip, load failure and failure isolation; verify with tests using fake Rust targets for each plugin-lifecycle scenario
- [x] 3.2 Run targets in parallel with `std::thread::scope`, calling `load` inside each thread; verify with a test where two slow fake targets finish in less than the sum of their durations

## 4. JS host

- [x] 4.1 Implement `JsPlugin`: runtime built in `load`, ES module loading from the plugin dir, `themectl` built-in module, rejection of imports outside the dir; verify with fixture plugins for relative and outside imports and a syntax error reported as `Failed`
- [x] 4.2 Call hooks with `ctx` converted to JS, check `supports` returns a bool, map thrown errors to `Outcome`, default `supports` from section or palette; verify with fixture plugins for each hook result scenario
- [x] 4.3 Add the deadline for module evaluation and each hook, and the `in_hook` load-time guard; verify with endless-loop fixtures at top level and in `apply` (short test deadline), a `check` timeout reported as failed, and a top-level `fs.write` fixture that writes nothing
- [x] 4.4 Verify globals do not leak between plugins with two fixture plugins run by `run_all`

## 5. API

- [x] 5.1 `paths` with `expand` (`~`, `$VAR`, `${VAR}`, `%VAR%` on Windows, unset variable throws); verify with unit tests, cfg-gated per OS and run by the CI matrix
- [x] 5.2 `fs` with symlink-preserving atomic write, permissions kept, skip on unchanged content, parent creation; verify with tempfile tests including a symlinked target (unix, and Windows when symlinks are allowed) and the unchanged case
- [x] 5.3 Per-hook change tracking comparing content at first touch and at hook end; verify a hook that writes and then restores a file reports `Unchanged`
- [x] 5.4 `edit.toml` and `edit.jsonc` with deep merge, `edit.replace`, `null` delete, one write per call, CRLF kept, file creation and parse errors; verify with `insta` snapshots of edited files with comments and a CRLF fixture
- [x] 5.5 `which` via the `which` crate and `exec` without a shell, default 10 s timeout capped at the hook deadline; verify with tests for `git --version`, a missing program, a capped timeout, and a `cfg(windows)` test running a `.cmd` script by bare name
- [x] 5.6 `asset` for plugin-relative paths (escape throws) and cached https downloads within the hook deadline; verify with a local test HTTP server for the cached and 404 cases, leaving no cache file on failure
- [x] 5.7 `color` helpers; verify with unit tests for the spec scenarios and invalid input
- [x] 5.8 `log` routed to `tracing` with the plugin name; verify with a test that captures the log line

## 6. Type declarations

- [x] 6.1 Write `src/plugin/themectl.d.ts` for the module, `edit.replace` and `ctx`, embed it, and write it to a given config root when it differs; verify with a tempfile test for create and unchanged cases
- [x] 6.2 Add the drift test comparing exported API names with the `.d.ts`; verify it fails when a name is removed from the `.d.ts`

## 7. Plugin check command

- [x] 7.1 Implement `themectl plugin check <dir>` using manifest validation and module loading without hooks, reporting all problems; verify with `assert_cmd` tests for a valid plugin, several problems and no side effects
- [x] 7.2 Check messages against `openspec/specs/user-facing-copy/spec.md`; verify by reviewing the `insta` snapshots of the command output

## 8. Docs

- [x] 8.1 Write `docs/plugins.md` with layout, manifest, hooks, `ctx`, API and an example plugin; verify the example passes `themectl plugin check`
- [x] 8.2 Mention `plugin check` and link `docs/plugins.md` in `README.md`; verify the link resolves

## 9. Integration

- [x] 9.1 Run an example plugin end to end with `run_all` and a fixture `ctx` in a temp home: writes a file, second run is unchanged; verify with an integration test, then `mise run check` on all three CI platforms
