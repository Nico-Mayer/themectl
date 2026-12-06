# Package Install Specification

## Purpose

Defines how themes and plugins are installed from git, pinned in
`themectl.lock`, updated, removed and restored on a new machine.

## Requirements

### Requirement: Lockfile
`themectl.lock` in the config root SHALL list themes under `[themes.<name>]` and plugins under `[plugins.<name>]`. A git entry SHALL hold `url`, `commit` (the full lowercase hash) and optionally `subdir` (plugins only); a local plugin SHALL hold `path` as an absolute path, written with `~` for the home folder. A missing lockfile SHALL mean nothing is installed. It is the only source of truth for cloned themes and plugins.

#### Scenario: Entry after install
- **WHEN** a theme is installed from `https://github.com/themectl/nord`
- **THEN** `themectl.lock` has `[themes.nord]` with that url and the full commit hash

#### Scenario: Same name, different kinds
- **WHEN** a theme and a plugin are both named `nord`
- **THEN** both entries exist and neither replaces the other

### Requirement: Lockfile validation
Loading the lockfile SHALL fail with a message naming the file and the entry when it does not parse, when a key is not a valid name, when an entry has both `url` and `path` or neither, or when `subdir` is not a relative path of plain folder names. Every command that reads the lockfile SHALL stop on this error; none SHALL treat a broken lockfile as empty.

#### Scenario: Merge conflict
- **WHEN** `themectl.lock` contains conflict markers
- **THEN** `install`, `set` and `doctor` fail with the file path and do not write the lockfile

#### Scenario: Entry escaping the data folder
- **WHEN** an entry has the key `../x` or `subdir = "../.."`
- **THEN** loading fails and names the entry, and no folder outside the data folder is touched

### Requirement: Git safety
themectl SHALL run git in a clone folder only when that folder contains `.git`, SHALL never prompt for credentials (no terminal prompt, no credential manager window, no stdin), and SHALL require `git` on `PATH` for install, update and sync.

#### Scenario: Folder without .git inside another repo
- **WHEN** `<data>/themes/nord` has no `.git` and the data folder lies inside a dotfiles git repo
- **THEN** update and sync refuse that folder with a message naming it, and the parent repo is unchanged

#### Scenario: Private or wrong url
- **WHEN** the url needs credentials
- **THEN** the command fails without waiting for input and names the url

#### Scenario: git missing
- **WHEN** `git` is not on `PATH`
- **THEN** the command fails and says git is required

### Requirement: Install from git
`themectl install <url>` SHALL fetch the default branch into a temporary folder in the data folder, decide the kind from `theme.toml` (theme) or `plugin.toml` (plugin), pin the fetched commit, move the folder to `<data>/themes/<name>` or `<data>/plugins/<name>`, and write the lock entry. Both files or neither SHALL be an error. It SHALL NOT edit `themectl.toml`.

#### Scenario: Theme installed
- **WHEN** the user runs `themectl install https://github.com/themectl/nord` and nord has the variants `dark` and `light`
- **THEN** `<data>/themes/nord` holds the clone, `nord:dark` resolves, and the output names the theme and short commit and suggests `themectl set nord:dark`

#### Scenario: Theme without variants installed
- **WHEN** the installed `theme.toml` has no `[variants]`
- **THEN** the output suggests `themectl set <name>`

#### Scenario: Not a theme or plugin
- **WHEN** the repository has neither file at the chosen folder
- **THEN** nothing is installed and the message names the url and folder

### Requirement: Install checks
Install SHALL accept `https://` urls and `file://` urls, which only work on the machine that has the path. `--subdir` SHALL only be allowed for plugins. A theme repository SHALL declare at least one theme that resolves. An existing folder at the target SHALL be refused, never overwritten. Leftover temporary folders SHALL be removed when an install starts.

#### Scenario: Plugin in a subfolder
- **WHEN** the user runs `themectl install <url> --subdir ghostty` and `ghostty/plugin.toml` exists in the repo
- **THEN** the plugin loads from `<data>/plugins/<name>/ghostty`

#### Scenario: Subdir for a theme
- **WHEN** `--subdir` points at a folder with `theme.toml`
- **THEN** nothing is installed and the message says themes must be at the repository root

#### Scenario: Unsupported URL
- **WHEN** the url starts with `git@` or `http://`
- **THEN** nothing is installed and the message asks for an `https://` url

#### Scenario: Folder already at the target
- **WHEN** `<data>/themes/nord` exists without a lock entry
- **THEN** nothing is installed and the message names the folder and says to remove it

#### Scenario: Old theme format
- **WHEN** the repository's `theme.toml` has `[defaults]`
- **THEN** nothing is installed and the message says to move the keys of `[defaults]` to the top level

### Requirement: Names on install
A theme's name SHALL be `--name` or the last segment of the url without `.git`, lowercased; a plugin's name SHALL be its manifest `name`. Install SHALL refuse a name that is invalid, already in the lockfile for the same kind, or, for themes, `random` or already a theme in either theme folder.

#### Scenario: Theme already present
- **WHEN** `catppuccin` exists in the own `themes/` and the user installs a repo named `catppuccin`
- **THEN** nothing is installed and the message suggests `--name`

#### Scenario: Plugin already installed
- **WHEN** plugin `ghostty` is in the lockfile
- **THEN** installing another plugin named `ghostty` fails and suggests `themectl update ghostty`

#### Scenario: Reserved theme name
- **WHEN** the user installs a theme repo named `random`
- **THEN** nothing is installed and the message suggests `--name`

### Requirement: Plugin trust prompt
Before installing a plugin, from git or a local folder, themectl SHALL show its source, short commit when there is one, name, version, description and platforms, and one line warning that plugins run code with the user's rights, then ask for confirmation. Without a terminal it SHALL require `--yes`. Themes SHALL install without a prompt.

#### Scenario: Declined
- **WHEN** the user answers no
- **THEN** nothing is installed and the temporary folder is removed

#### Scenario: Script without --yes
- **WHEN** `themectl install <plugin-url>` runs without a terminal and without `--yes`
- **THEN** it fails without installing and suggests `--yes`

### Requirement: Local plugins
`themectl install <dir>` SHALL accept an existing folder with a valid `plugin.toml`, write a `path` entry under the manifest name and copy nothing; changes in the folder apply on the next run. A local folder with `theme.toml` SHALL be refused with a hint to put own themes in the config root's `themes/`.

#### Scenario: Plugin development
- **WHEN** the user runs `themectl install ./my-plugin` and then edits `index.js`
- **THEN** the next `themectl set` runs the edited code

### Requirement: Local plugin problems
A `path` entry whose folder is missing SHALL make that plugin inactive with one warning naming the plugin and path. When the manifest name no longer matches the lock key, the plugin SHALL be reported as failed with both names.

#### Scenario: Missing local folder
- **WHEN** the lockfile has a `path` entry that does not exist on this machine
- **THEN** other plugins run, one warning names the plugin and path, and it does not suggest `themectl sync`

#### Scenario: Renamed in the manifest
- **WHEN** `my-plugin/plugin.toml` now says `name = "other"`
- **THEN** the plugin fails with a message naming `my-plugin` and `other`

### Requirement: Uninstall
`themectl uninstall <name>` (alias `rm`) SHALL remove the lock entry and the clone, without running the plugin's `reset`; a local plugin's folder SHALL be kept. When a theme and a plugin share the name, it SHALL require `--theme` or `--plugin`. A clone with local changes SHALL only be removed after confirmation or with `--yes`. Settings SHALL stay unchanged.

#### Scenario: Current theme removed
- **WHEN** the current theme is `nord:dark` and the user uninstalls `nord`
- **THEN** it is removed and a warning says the current theme is gone

#### Scenario: Edited clone
- **WHEN** a cloned theme has edited files and the user runs `themectl uninstall` without a terminal or `--yes`
- **THEN** nothing is removed and the message names the folder

#### Scenario: Unknown name
- **WHEN** no entry has that name
- **THEN** nothing changes and the message suggests `themectl plugin list` or `themectl list`

#### Scenario: Alias
- **WHEN** the user runs `themectl rm nord`
- **THEN** it behaves exactly like `themectl uninstall nord`

### Requirement: Update
`themectl update [name]` SHALL ask the remote of every git entry, or the named one, for the commit of its default branch. An entry whose remote commit, pinned commit and clone commit are equal SHALL be reported "up to date" without a fetch. Other entries SHALL be fetched and moved, printing old and new short commits. A clone with local changes SHALL be moved only after confirmation that names it and says changes are lost; without a terminal it SHALL be skipped unless `--yes` is given.

#### Scenario: New commit
- **WHEN** the theme repo has a new commit
- **THEN** the clone and lock entry move to it and the output shows both short commits

#### Scenario: Local changes
- **WHEN** a cloned theme has edited files, its repo has a new commit, and the update runs without a terminal or `--yes`
- **THEN** it is skipped and the message names the folder

#### Scenario: Nothing new
- **WHEN** the remote commit of an entry equals its pinned commit and the clone is at that commit
- **THEN** the entry is reported "up to date" and nothing is fetched into its clone

#### Scenario: Local changes and nothing new
- **WHEN** a cloned theme has edited files and its repo has no new commit
- **THEN** it is reported "up to date" without a prompt and the edited files stay as they are

#### Scenario: Clone not at the pinned commit
- **WHEN** the remote commit equals the pinned commit but the clone is at another commit
- **THEN** the entry is handled like an entry with a new commit, including the local changes rule

### Requirement: Plugin update safety
Update SHALL refuse a plugin whose new commit has no `plugin.toml` or a changed `name` or `api`, keep it on its commit, and name the commands to reinstall it.

#### Scenario: API changed
- **WHEN** the plugin's new commit declares `api = 2`
- **THEN** that plugin stays on its commit and the message shows `themectl uninstall <name>` and `themectl install <url>`

### Requirement: Sync
`themectl sync` SHALL bring every git entry to its pinned commit: fetch missing entries and check out the pinned commit in existing clones. Clones with local changes SHALL follow the same confirmation or `--yes` rule as `update`. A clone already at its pinned commit SHALL be reported "up to date" without a prompt, even with local changes. It SHALL NOT delete folders without a lock entry and SHALL skip `path` entries.

#### Scenario: New machine
- **WHEN** the lockfile lists two themes and one plugin and the data folder is empty
- **THEN** all three are fetched at their pinned commits

#### Scenario: Lock moved on another machine
- **WHEN** the lock pins a newer commit than the local clone
- **THEN** sync checks out the pinned commit

#### Scenario: Local changes at the pinned commit
- **WHEN** a cloned theme at its pinned commit has edited files and sync runs without `--yes`
- **THEN** it is reported "up to date" without a prompt and the edited files stay as they are
