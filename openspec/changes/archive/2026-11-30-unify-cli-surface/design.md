# Design

## Context

See `proposal.md` for the motivation and `specs/cli-conventions/spec.md`
for the rules. The whole surface is declared with clap derive in
`src/main.rs` (`Cli`, `Command`, `CacheCommand`) and in `src/cli/`
(`WallpaperCommand`, `PluginCommand`, `ScheduleCommand`). themectl is a
binary crate without a library target, so `Cli` is only reachable from a
unit test inside `src/main.rs`.

State today that the design builds on:

- `Command::Wallpaper` holds `Option<WallpaperCommand>`; `None` opens the
  picker. Every other group holds its subcommand directly, so clap
  already prints help for it.
- `WallpaperCommand::Set` takes `file: Option<PathBuf>` and a `--random`
  flag. `Command::Set` takes `theme: Option<String>` and matches the
  text `random`.
- Short flags exist only on `--verbose` and `--yes`; clap adds `-h` and
  `-V`.
- `list`, `current`, `doctor` and `plugin list` print JSON with
  `serde_json::to_string_pretty` from a `Serialize` row type.
- Waiting feedback is drawn on stderr only (`operation-feedback`), so
  `search --json` needs no change to keep stdout clean.

## Goals / Non-Goals

**Goals:**

- One place that fails when a new command breaks a checkable rule.
- Every behavior change is a small edit to the clap declarations plus
  the text that names the old commands.

**Non-Goals:**

- No deprecation period and no hidden aliases for removed names. There
  are no users yet.
- No new commands and no change to what an existing command does beyond
  the specs in this change.
- No rename of internal functions such as `job::install`. They describe
  the OS job, not the command, and renaming them only adds diff.
- No skill and no new crate.

## Decisions

### A unit test walks the clap tree

A test in `src/main.rs` calls `Cli::command()` and visits every command
recursively. It checks:

- `debug_assert()` passes.
- Aliases: for each command, `get_all_aliases()` equals the table entry
  for its name (`list` -> `ls`, `uninstall` -> `rm`, else empty), and
  each alias is visible.
- Short flags: each argument's short form is absent, or its
  `(long, short)` pair is in the table.
- Groups: a command with subcommands requires one and prints help when
  run bare (`is_subcommand_required_set()` and
  `is_arg_required_else_help_set()`), so no group has a default action.
- JSON: the test holds one list, `NO_JSON`: the leaf command paths that
  change something, plus `completions`. Every leaf except clap's own
  `help` must either be on it or have a `--json` argument, and every
  entry must name an existing command. A new command fails until that
  is decided.

Failures name the full command path. Alternative considered: an
integration test that parses `--help` output. It is slower and breaks on
help formatting, while the clap introspection API gives the same facts
directly.

The rules "one meaning per verb", "random is a value" and "a missing
value opens a picker" cannot be read from the tree. They are covered by
the behavior tests in `tests/` and by review against the spec.

### Bare `wallpaper` uses clap's default

`Command::Wallpaper` changes from `Option<WallpaperCommand>` to a plain
subcommand, like `Plugin` and `Schedule`. clap then prints the group
help on its own. The picker code moves from the `None` arm to the
`Set` arm without a value.

### `wallpaper set` takes one optional value

`Set { file: Option<PathBuf> }` with no flag. The handler matches in
this order:

1. No value: picker when `output::interactive()`, else fail and suggest
   `themectl wallpaper set random` or `themectl wallpaper set <file>`.
2. The value is exactly `random`: pick a new candidate.
3. Anything else: a file path, made absolute as today.

Only the exact lowercase text `random` is the keyword, the same as
`themectl set random`. `./random` (or `.\random` on Windows) is a path,
because it is not equal to the text `random`. Alternative considered: a
`value_parser` enum of `Random | File`. It adds a type for one
comparison.

### JSON shapes

Each new output is a `Serialize` type printed like the existing ones.

- `wallpaper list --json`: array of `{ path }`. An object, not a bare
  string, so it matches `list --json` and `plugin list --json` (arrays
  of objects) and can gain fields later without breaking readers.
- `schedule status --json`:
  `{ registered, binary, binary_exists, schedule, last_error }`.
  `binary` and `last_error` are null when absent. `schedule` is null
  without `[schedule]`, else
  `{ light: { at, theme }, dark: { at, theme },
  active: { appearance, since }, next: { appearance, at } }`. Slot `at`
  and `theme` are the configured values. `since` and `next.at` are
  RFC 3339 timestamps with the local offset, because JSON readers need
  an unambiguous time; the text output keeps its short local format.
- `search --json`: array of `{ kinds, repo, description, url, stars }`
  in the printed order. `kinds` is an array because one repository can
  be both.
- `plugin check --json`: `{ name, dir, valid, problems }`. When `<dir>`
  is not a directory the command fails as today, with text on stderr:
  that is a failure to run the check, not a check result, and it follows
  the rule that errors stay text.

### Schedule verbs change only at the surface

`ScheduleCommand::Install` and `Uninstall` become `Enable` and
`Disable`. The texts that name the command change with them: three
messages in `src/cli/schedule.rs` and the `[schedule]` description in
`src/core/schema.rs` (with its insta snapshot). The job definition is
untouched, so a job registered by an older binary keeps running
`themectl auto`. This holds on launchd, Task Scheduler and systemd.

### Aliases stay inline in each command spec

The table in `cli-conventions` is the rule. The command specs still say
"(alias `ls`)" next to the command, so a reader of one spec sees the
full syntax without opening another.

## Risks / Trade-offs

- [Muscle memory: `themectl wallpaper` no longer opens the picker] ->
  The group help it prints lists `set`, and `README.md` shows
  `themectl wallpaper set` as the picker.
- [A read command can be put on `NO_JSON` by mistake] -> The list is
  short and reviewed, and the spec names the read commands.
- [`job::status()` asks the real OS and has no test override, so a test
  cannot assert `registered` or `binary`] -> The `schedule status --json`
  test asserts the keys and the `schedule` object only. The "JSON
  without a job" scenario is a manual check.
- [`search` calls a fixed GitHub url, so no test runs `search --json`
  end to end] -> A unit test covers the serialized shape; the `[]` case
  and the flag wiring are a manual check.
- [A wallpaper file named `random` in the current folder is shadowed]
  -> The spec states `./random`; the same limit already holds for a
  theme named `random`.
- [Shell completion scripts installed earlier still offer `use`,
  `apply` and `--random`] -> They are generated from the clap tree, so
  running `themectl completions <shell>` again fixes them.

## Migration Plan

One release with all changes; no compatibility layer. Rollback is a
revert of the commit. No data on disk changes: state, lock, settings and
registered jobs keep their format.

The commit is a plain `feat`, so `svu` picks 1.2.0 and not 2.0.0: with no
users yet, a major version would signal a break that nobody sees.
