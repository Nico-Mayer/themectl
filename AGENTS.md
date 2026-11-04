# themectl

CLI that applies a `family/variant` theme to many tools in one pass.

Rust rewrite in progress on branch `rust-rewrite`. The Go version lives on
`main`. The core supports no apps itself: app support comes from plugins.

## Commands

Run tasks with `mise run <task>`.

- `check` - fmt check, clippy and tests, run before finishing (CI runs this)
- `fmt` - `cargo fmt`
- `release [next|major|minor|patch]` - bump, commit, tag and push from
  `main`; the dist workflow builds the release

## Layout

- `src/` - the `themectl` crate
- `openspec/` - specs and change proposals

## Conventions

- User-facing text follows `openspec/specs/user-facing-copy/spec.md`.
- Changed user-facing behavior: update `README.md`.

## Rewrite plan

### How we work

- One topic at a time: discuss it, decide, then introduce it.
- Set up the repo and agent workflow first. Real implementation starts only
  after that.
- Record each decision here so later sessions keep track.

### Decided

- Plugins in JS, run by `rquickjs`. Plugins export `check`, `supports`,
  `apply` and `reset`, like the old Go `Integration` interface.
- Plugin install: `git clone` from an https URL, commit pinned in a lockfile.
- Plugin discovery: a GitHub repo topic.
- Sync plugin API: no async runtime.
- One crate. A test fails on schema drift.
- Crates: `clap` + `clap_complete`, `demand` (prompts), `anyhow`,
  `thiserror`, `tracing`, `serde`, `toml`, `toml_edit`, `jsonc-parser`
  (`cst`), `rquickjs`, `ureq`, `etcetera`, `schemars`. Dev: `insta`,
  `tempfile`, `assert_cmd`. Git runs through the `git` binary.
- Release: `svu` + `cargo-release` + `dist` (shell and PowerShell
  installers). First Rust release is `1.0.0` via `mise run release major`.
- hk: `cargo fmt` on pre-commit, clippy with `-D warnings` on pre-push.
- Agent skills: `rust-best-practices` only. Use `find-docs` for crate docs.

### Roadmap

1. [x] Clean branch: Go code, Go skills and old specs removed
2. [x] Tooling: Rust toolchain, mise tasks, CI, release flow
3. [x] hk Rust steps, prompt crate (`demand`)
4. [ ] Plugin contract: manifest, hooks, API surface, `themectl.d.ts`
5. [ ] Core: theme parsing and variant resolution, store, settings, CLI
6. [ ] Plugin host and API
7. [ ] Plugin install, update and discovery
8. [ ] Own plugins for the apps in daily use
9. [ ] Docs, then merge into `main` and release `1.0.0`
