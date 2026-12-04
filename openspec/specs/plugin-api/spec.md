# Plugin API Specification

## Purpose

Defines the `themectl` module that plugins import to read and write files,
edit config files safely, run commands, fetch assets, work with colors and
log, plus the type declarations that describe it.

## Requirements

### Requirement: Module and imports
Plugins SHALL import helpers from the built-in module `themectl`. A plugin MAY import relative modules inside its own directory and SHALL NOT import anything else.

#### Scenario: Relative import
- **WHEN** `index.js` imports `./colors.js` from the plugin directory
- **THEN** the import succeeds

#### Scenario: Import outside the plugin
- **WHEN** `index.js` imports `../other/index.js`
- **THEN** loading fails with a message naming the plugin and the import

### Requirement: No side effects while loading
During module evaluation, outside a hook, every function in `fs`, `edit`, `exec` and `asset` SHALL throw. `paths`, `which`, `color` and `log` SHALL stay usable.

#### Scenario: Write at top level
- **WHEN** `index.js` calls `fs.write` at the top level
- **THEN** loading fails, the file is not written, and the message names the plugin

### Requirement: Paths
`paths` SHALL provide `home`, `config`, `data` and `cache` for the current OS, and `expand(path)` SHALL expand a leading `~` or `~/` and environment variables (`$VAR`, `${VAR}`, and `%VAR%` on Windows). An unset variable SHALL throw; `~user` is not expanded.

#### Scenario: Config dir on Linux
- **WHEN** `XDG_CONFIG_HOME` is unset on Linux
- **THEN** `paths.config` is `~/.config` expanded

#### Scenario: Config dir on Windows
- **WHEN** a plugin reads `paths.config` on Windows
- **THEN** it is the roaming AppData directory

#### Scenario: Expand home
- **WHEN** a plugin calls `paths.expand("~/.config/ghostty")`
- **THEN** it returns an absolute path under the home directory

#### Scenario: Unset variable
- **WHEN** a plugin calls `paths.expand("$NOPE/x")` and `NOPE` is unset
- **THEN** it throws and names `NOPE`

### Requirement: File access
`fs` SHALL provide `read`, `write`, `remove` and `exists` for UTF-8 text files. `write` SHALL create missing parent directories, replace the file atomically and skip writing when the content is unchanged. `remove` of a missing file SHALL succeed.

#### Scenario: Symlinked config
- **WHEN** `fs.write` or `edit.*` targets a symlink into a dotfiles repo
- **THEN** the symlink stays, the file it points to gets the new content and keeps its permissions

#### Scenario: Unchanged content
- **WHEN** `fs.write` is called with the content already in the file
- **THEN** the file is not touched and it is not reported as changed

#### Scenario: Missing parent dir
- **WHEN** `fs.write` targets a path whose parent does not exist
- **THEN** the parent is created and the file is written

### Requirement: Touch a file
`fs.touch(path)` SHALL set the modified time of `path` to now without changing its content. On Windows, when `path` is a symlink, it SHALL update the link itself and leave the target alone; on macOS and Linux it MAY follow the link. A missing `path` SHALL be left alone without an error. A touched file SHALL NOT be reported as changed.

#### Scenario: Reload trigger through a symlink on Windows
- **WHEN** a plugin on Windows touches `settings.json`, a symlink into a dotfiles repo
- **THEN** the link's modified time is now, the target's modified time and the content stay the same

#### Scenario: Regular file
- **WHEN** a plugin touches a regular file
- **THEN** its modified time is now and its content is the same

#### Scenario: Missing file
- **WHEN** a plugin touches a path that does not exist
- **THEN** no file is created and the hook continues

#### Scenario: Not a change
- **WHEN** a plugin only touches a file during `apply`
- **THEN** the outcome is unchanged, not updated

#### Scenario: Feature detection
- **WHEN** a plugin checks `typeof fs.touch === "function"`
- **THEN** it is true, and `themectl.d.ts` declares `touch(path: string): void`

### Requirement: Safe config edits
`edit.toml(path, obj)` and `edit.jsonc(path, obj)` SHALL set the given keys in one write and SHALL keep all other keys, comments, formatting and line endings. Plain objects merge into existing tables; `edit.replace(obj)` replaces the whole table; other values replace; `null` deletes. A missing file SHALL be created.

#### Scenario: Comments kept
- **WHEN** `edit.jsonc(path, { "workbench.colorTheme": "x" })` runs on a file with comments
- **THEN** only that key changes and every comment remains

#### Scenario: Nested merge
- **WHEN** `edit.toml(path, { colors: { primary: "#fff" } })` runs and `[colors]` has other keys
- **THEN** `colors.primary` is set and the other keys stay

#### Scenario: Replace a table
- **WHEN** `edit.jsonc(path, { "workbench.colorCustomizations": edit.replace({ a: 1 }) })` runs and the table holds keys from a previous theme
- **THEN** the table holds only `a`, in a single write

#### Scenario: CRLF file
- **WHEN** an edit adds a key to a file with CRLF line endings
- **THEN** every line in the file still ends with CRLF

#### Scenario: Delete key
- **WHEN** a key's value is `null`
- **THEN** the key is removed and nothing else changes

#### Scenario: Unparseable file
- **WHEN** the target file has a syntax error
- **THEN** the call throws with the path and parse error, and the file is not changed

### Requirement: Running commands
`exec(cmd, args, { timeout })` SHALL find `cmd` like `which` and run it without a shell, returning `{ code, stdout, stderr }`. A non-zero exit SHALL NOT throw. A missing program or an exceeded timeout (default 10 s, never past the hook deadline) SHALL throw. `which(name)` SHALL return the path or null; on Windows it SHALL honor `PATHEXT`.

#### Scenario: Non-zero exit
- **WHEN** the program exits with code 1
- **THEN** `exec` returns `code` 1 and does not throw

#### Scenario: Program missing
- **WHEN** `which("kitty")` finds nothing
- **THEN** it returns null

#### Scenario: Windows command script
- **WHEN** a plugin on Windows calls `exec("code", ["--version"])` and only `code.cmd` is on `PATH`
- **THEN** `code.cmd` runs

#### Scenario: Timeout past the hook deadline
- **WHEN** `exec` asks for a 10 minute timeout with 5 seconds left in the hook
- **THEN** the program is stopped after about 5 seconds and `exec` throws

### Requirement: Color helpers
`color` SHALL provide `mix(a, b, t)`, `lighten(c, amount)`, `darken(c, amount)`, `alpha(c, a)` and `luminance(c)`. Colors SHALL be `#rrggbb` or `#rrggbbaa` strings and results SHALL use the same form. Invalid colors SHALL throw.

#### Scenario: Mix halfway
- **WHEN** `color.mix("#000000", "#ffffff", 0.5)` is called
- **THEN** it returns a mid gray in `#rrggbb` form

#### Scenario: Alpha
- **WHEN** `color.alpha("#ff0000", 0.5)` is called
- **THEN** it returns `#ff000080`

#### Scenario: Invalid color
- **WHEN** `color.lighten("red", 0.1)` is called
- **THEN** it throws and names the value

### Requirement: Logging
`log.debug`, `log.info` and `log.warn` SHALL write messages tagged with the plugin name to themectl's log output.

#### Scenario: Warning
- **WHEN** a plugin calls `log.warn("font not found")`
- **THEN** the warning appears with the plugin name

### Requirement: Type declarations
themectl SHALL ship a `themectl.d.ts` describing the module and `ctx`, and SHALL write it to the config root when its content differs. It SHALL list every function the module exports. The core change calls this on every run.

#### Scenario: Fresh config root
- **WHEN** themectl runs and the config root has no `themectl.d.ts`
- **THEN** the file is created

#### Scenario: Declarations match the module
- **WHEN** a function is added to the module without updating `themectl.d.ts`
- **THEN** the test suite fails

### Requirement: Asset lookup
`asset(src, options)` SHALL return a local file path. A relative `src` SHALL resolve inside the plugin directory, or with `{ from: "theme" }` inside the variant folder first and then the theme folder (only the theme folder for a theme without variants); one that escapes SHALL throw. An `https://` URL SHALL be downloaded once into the cache and reused, within the hook deadline. Other URL schemes SHALL throw.

#### Scenario: Relative path escapes
- **WHEN** a plugin calls `asset("../other/x.png")`
- **THEN** it throws and names the path

#### Scenario: Cached download
- **WHEN** `asset` is called twice with the same URL
- **THEN** the second call makes no network request and returns the same path

#### Scenario: Download fails
- **WHEN** the URL returns HTTP 404
- **THEN** `asset` throws with the URL and status, and nothing is cached

#### Scenario: Theme file from the variant folder
- **WHEN** a plugin calls `asset("nvim.lua", { from: "theme" })` and both `catppuccin/latte/nvim.lua` and `catppuccin/nvim.lua` exist
- **THEN** it returns the variant's file

#### Scenario: Theme file from the theme folder
- **WHEN** only `catppuccin/nvim.lua` exists
- **THEN** it returns the theme folder's file

#### Scenario: Theme without variants
- **WHEN** `everforest` is applied and a plugin calls `asset("nvim.lua", { from: "theme" })` with `everforest/nvim.lua` present
- **THEN** it returns `everforest/nvim.lua`

#### Scenario: Theme file missing
- **WHEN** neither folder has the file
- **THEN** it throws and names the file and the theme id
