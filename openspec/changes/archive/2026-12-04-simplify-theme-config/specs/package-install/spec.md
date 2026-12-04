## MODIFIED Requirements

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
