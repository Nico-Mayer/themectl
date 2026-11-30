# Proposal

## Why

The command surface grew one command at a time and no rule says how a new
command is named, aliased or flagged. So `list` has `ls` but
`wallpaper list` and `plugin list` do not, `set` has three names,
`install` means two things, and only some read commands print JSON.
themectl has no users yet, so this is the moment to fix the surface once,
with breaking changes, and write the rules down.

## What Changes

- Add a conventions spec with seven rules for the command surface, and a
  test that fails when a command breaks the checkable ones.
- **BREAKING** `set` loses the aliases `use` and `apply`.
- `list` gets the alias `ls` at every level: also `wallpaper ls` and
  `plugin ls`. `uninstall` gets the alias `rm`. No other aliases exist.
- **BREAKING** `schedule install` and `schedule uninstall` become
  `schedule enable` and `schedule disable`, so `install` and `uninstall`
  only mean themes and plugins.
- **BREAKING** bare `themectl wallpaper` prints help like every other
  group. The picker moves to `themectl wallpaper set` without a value,
  the same way `themectl set` works.
- **BREAKING** `wallpaper set --random` becomes `wallpaper set random`,
  the same way `set random` works.
- `--json` is added to `wallpaper list`, `schedule status`, `search` and
  `plugin check`, so every command that only reads has it.
- Short flags stay limited to `-v`, `-y`, `-h` and `-V`. This is the
  current state, now written as a rule.
- Messages, the settings schema text, `README.md` and `docs/` name the
  new commands.

## Capabilities

### New Capabilities

- `cli-conventions`: the rules every themectl command follows: one
  meaning per verb, the alias table, where a command lives, how a
  missing value and `random` behave, which commands print JSON, and the
  short flag table.

### Modified Capabilities

- `theme-cli`: `set` has no aliases; `wallpaper set` takes a file,
  `random` or nothing (picker); bare `wallpaper` prints help;
  `wallpaper list` gets `ls` and `--json`.
- `theme-schedule`: the job commands are `schedule enable` and
  `schedule disable`; `schedule status` gets `--json`.
- `package-install`: `uninstall` gets the alias `rm`.
- `package-discovery`: `search` gets `--json`; `plugin list` gets the
  alias `ls`.
- `plugin-manifest`: `plugin check` gets `--json`.

## Impact

- Code: `src/main.rs` and `src/cli/` (`theme.rs`, `schedule.rs`,
  `plugin.rs`, `search.rs`), the schedule hint in `src/core/schema.rs`
  and its snapshot.
- Tests: `tests/core_cli.rs`, `tests/install_cli.rs`,
  `tests/schedule_cli.rs`, `tests/plugin_check.rs`, plus the new surface
  test.
- Docs: `README.md`, `docs/plugins.md`, and one line under Conventions in
  `AGENTS.md`.
- Scripts and shell history that use `use`, `apply`, `schedule install`,
  `schedule uninstall`, bare `wallpaper` or `--random` break. A
  registered schedule job keeps working, because it runs `themectl auto`.
- No new dependencies. Nothing is platform-specific: the change is the
  same on macOS, Linux and Windows.
