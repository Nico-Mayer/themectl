# Tasks

## 1. Aliases

- [x] 1.1 In `src/main.rs`, remove `use` and `apply` from `set` and add the visible alias `rm` to `uninstall`; in `src/cli/theme.rs` and `src/cli/plugin.rs`, add the visible alias `ls` to `wallpaper list` and `plugin list`. Verify in `tests/core_cli.rs` and `tests/install_cli.rs`: change the existing `use catppuccin/latte` case in `set_theme` to expect an unknown command, and add cases that `rm <name>` removes an install, `plugin ls` and `wallpaper ls` print the same as `list`
- [x] 1.2 Update the alias notes in the `README.md` usage block (`set` without aliases, `rm`, `ls` on all three lists) and verify each documented alias runs against a debug build

## 2. Wallpaper group

- [x] 2.1 Make `Command::Wallpaper` a required subcommand so bare `themectl wallpaper` prints the group help. Verify with a test in `tests/core_cli.rs` that it fails, prints usage that names `set` and `list`, and leaves the state file unchanged
- [x] 2.2 Change `wallpaper set` to one optional value without `--random`, handled as described in `design.md` (no value: picker or a failure without a terminal; `random`; file path). Update the one message in `src/cli/theme.rs` that names `--random`. Verify in `tests/core_cli.rs`: update the two existing `--random` cases, and add cases for `set random` avoiding the current wallpaper, `set ./random` using the file, `set` without a terminal suggesting `themectl wallpaper set random`, `set random` without candidates, and `set --random` failing as an unknown flag
- [x] 2.3 Add `--json` to `wallpaper list`, printing an array of `{ path }`. Verify with tests for a theme with candidates and for `[]` with exit code 0
- [x] 2.4 Update the wallpaper lines in the `README.md` usage block and verify each documented command runs against a debug build

## 3. Schedule

- [x] 3.1 Rename the `schedule` subcommands to `enable` and `disable`, and update the messages in `src/cli/schedule.rs` and the `[schedule]` description in `src/core/schema.rs`. Verify by updating `tests/schedule_cli.rs` (rename `schedule_status_and_install_without_schedule`; enable without `[schedule]` shows the example, `schedule install` fails as unknown, status suggests `themectl schedule enable`) and by accepting the changed settings schema snapshot with `cargo insta review`
- [x] 3.2 Add `--json` to `schedule status` with the shape in `design.md`. Verify in `tests/schedule_cli.rs` with `THEMECTL_NOW`: with `[schedule]` all five keys exist and the `schedule` object matches, and with no `[schedule]` it is null with exit code 0. Do not assert `registered` or `binary`: they come from the real OS job. Check those two by hand on a machine without a job
- [x] 3.3 Update `README.md` (quick start, usage block, Schedule section) to `schedule enable` and `schedule disable`, and verify `rg "schedule (un)?install" README.md docs src tests` finds nothing

## 4. JSON on search and plugin check

- [x] 4.1 Add `--json` to `search`, printing an array of `{ kinds, repo, description, url, stars }`; no results prints `[]`. Verify with a unit test in `src/cli/search.rs` that serializes the merged test fixtures (one repository with both kinds, one null description), and run `themectl search --json` and `themectl search zzzznope --json` once by hand, because no test reaches the network
- [x] 4.2 Add `--json` to `plugin check`, printing `{ name, dir, valid, problems }` with the same exit code; a `<dir>` that is not a directory stays a text error. Verify in `tests/plugin_check.rs` for a valid plugin, a plugin with several problems, and a missing folder (stdout empty)
- [x] 4.3 Add `--json` to the `search`, `plugin check`, `wallpaper list` and `schedule status` lines of the `README.md` usage block and mention `plugin check --json` in `docs/plugins.md` next to the check command. Verify each documented command parses with `--json --help`

## 5. Conventions check

- [x] 5.1 Add the clap tree test to `src/main.rs` as described in `design.md`: `debug_assert`, the alias table, the short flag table, groups that require a subcommand and print help when bare, and the `NO_JSON` list. Verify it passes with `cargo test`, and that it fails with the command path in the message when you temporarily remove `ls` from `plugin list` and when you temporarily remove one command from `NO_JSON`
- [x] 5.2 Add one line under Conventions in `AGENTS.md`: the command surface follows `openspec/specs/cli-conventions/spec.md`. Verify the path matches the spec folder of this change

## 6. Integration

- [x] 6.1 Run `mise run check` and verify fmt, clippy and all tests pass
- [x] 6.2 Run `rg -n "wallpaper set --random|\(use, apply\)|schedule (un)?install" --glob '!openspec/**'` and verify it finds nothing
- [ ] 6.3 Push and verify CI passes on Ubuntu, macOS and Windows

## Workflow follow-up

- Review the code with the `subagent-code-review` skill and fix its findings.
- Archive the change with `/opsx:archive` after CI passes.
