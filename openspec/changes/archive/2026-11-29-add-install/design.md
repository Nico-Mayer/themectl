# Design

## Context

Plugins load from every folder in `<data>/plugins/` (`apply::targets`) and
cloned themes from every folder in `<data>/themes/` (`Store`). Nothing
records where they came from. Decisions are in `AGENTS.md` ("Decided:
plugin manifest", "Decided: core"); the specs hold the requirements. The
Go version on `main` had `install`, `uninstall` and `update` for themes
(`internal/store/install.go`, `update.go`, `internal/git`), the reference
for clone handling.

## Goals / Non-Goals

**Goals:**
- The lockfile is the only source of truth, so the same `themectl.lock`
  gives the same setup on every machine.
- One git code path for install, update and sync that tests can run
  against local repositories.
- No git command can touch anything outside the clone it is meant for.

**Non-Goals:**
- Tags or branches other than the default branch.
- Cleaning up folders without a lock entry; `doctor` only reports them.
- Locking against two themectl runs at the same time: a personal CLI; an
  atomic write keeps the file valid, a lost entry is fixed by reinstalling.

## Decisions

### Module layout

```
src/core/lock.rs     Lock { themes, plugins }: load, validate, save, folders
src/core/git.rs      fetch_into, head, checkout, is_dirty, show
src/core/install.rs  install, uninstall, update, sync; return reports
src/cli/install.rs   prompts, output, the commands
src/cli/search.rs    GitHub search
```

### Lockfile format

```toml
[themes.nord]
url = "https://github.com/Themectl-Themes/nord"
commit = "3f2a…"

[plugins.ghostty]
url = "https://github.com/example/themectl-plugins"
subdir = "ghostty"
commit = "9c1b…"

[plugins.my-plugin]
path = "~/code/my-plugin"
```

Parsed into `BTreeMap<String, toml::Table>` and checked by hand, so every
error can name the entry: valid key (`store::valid_name` for themes, the
manifest rule for plugins), exactly one of `url` and `path`, `commit` with
`url`, `subdir` made only of `Component::Normal` parts. Saved sorted with
`write_atomic`. `path` is stored from `std::path::absolute` (not
`canonicalize`, which yields `\\?\` paths on Windows) with the home prefix
replaced by `~` and `/` separators.

### One git path

Install, update and sync all use the same steps on a folder that has
`.git`:
1. new folder: `git init`;
2. `git fetch --depth 1 <url from the lock or argument> <HEAD | commit>`;
3. `git rev-parse FETCH_HEAD`;
4. `git checkout --detach --force FETCH_HEAD`.

No `clone` and no `origin` remote, so the url in the lock is always the one
used, even after a user edits it. Update also runs
`git show FETCH_HEAD:<path>` (`plugin.toml` or `<subdir>/plugin.toml`, with
`/`) to check `name` and `api` before step 4. Dirty check:
`git status --porcelain`.

Every git call: `-C <dir>` with `<dir>/.git` checked first,
`GIT_CEILING_DIRECTORIES=<dir's parent>` as a second guard,
`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, stdin null. GitHub serves
fetches by commit hash; test repos set `uploadpack.allowReachableSHA1InWant`.

`file://` urls work through the same path; they exist for tests and only
work on the machine that has the path.

### Temporary folders

Install fetches into `<data>/.tmp/<random>` (same drive as the target),
then renames into place. `.tmp` is cleared at the start of each install,
so an interrupted install leaves nothing behind for long. An existing
target folder is an error, never overwritten.

### Loading from the lock

`apply::targets` builds plugin folders from the lock: git entries map to
`<data>/plugins/<name>[/<subdir>]`, path entries to the expanded path. It
returns missing git entries, missing path entries and folders without an
entry next to the targets. A plugin whose manifest name differs from its
lock key becomes a broken target with both names. `Store::new` takes the
lock; `families`, `family_dir` and wallpaper sources only see cloned
families with an entry.

### Pinned commit check

`doctor` reads each clone's commit with `git rev-parse HEAD` and compares
it with the lock; a difference suggests `themectl sync`.

### Prompts

`demand::Confirm` for the plugin trust prompt (git and local) and for
discarding local changes in `update` and `sync`, only when
`output::interactive()`; otherwise `--yes` or a skip.

### Search

`GET https://api.github.com/search/repositories` with
`q=topic:themectl-theme <query>` (and `themectl-plugin`) set through
ureq's query builder, `sort=stars`, `per_page=50`, `User-Agent: themectl`,
`Authorization: Bearer $GITHUB_TOKEN` when set. 403 or 429 with
`x-ratelimit-remaining: 0` is the rate-limit error. Results are merged by
`full_name`. Parsing and status mapping are unit-tested on saved responses.

## Risks / Trade-offs

- [A broken shared lockfile] -> every command stops with the file and entry
  named; nothing writes over it.
- [Fetch by commit hash needs server support] -> GitHub allows it; a
  failure names the url and commit.
- [The hand-copied themes on this machine stop loading] -> migration
  removes them first, then installs the 8 repos.
- [`file://` entries in a shared lockfile] -> documented as one-machine
  only.
- [Search depends on the network and rate limits] -> clear error with the
  `GITHUB_TOKEN` hint; no other command needs the network except git.
