# Plugin Lifecycle Specification

## Purpose

Defines which plugins run when a theme is applied, the order of their hooks,
what each hook receives, and how results and failures are reported. JS
plugins and Rust builtins follow the same lifecycle.

## Requirements

### Requirement: One contract for plugins and builtins
Builtins SHALL follow the same lifecycle, enable list, settings and output as JS plugins, so a user cannot tell them apart.

#### Scenario: Builtin in the enable list
- **WHEN** `plugins = ["wallpaper", "ghostty"]` is set and a theme is applied
- **THEN** the builtin `wallpaper` and the plugin `ghostty` run and report results the same way

### Requirement: Enabled plugins
All installed plugins and builtins SHALL be enabled by default. When the settings set `plugins = [...]`, only the listed ones SHALL be enabled.

#### Scenario: No enable list
- **WHEN** the settings have no `plugins` key
- **THEN** every installed plugin and builtin is enabled

#### Scenario: Enable list limits
- **WHEN** `plugins = ["ghostty"]` and `nvim` is also installed
- **THEN** `nvim` does not run

### Requirement: Platform filter
An enabled plugin whose `platforms` excludes the current OS SHALL be skipped before any hook runs and SHALL produce no warning or skip message at normal verbosity, only a debug log. This is a deliberate exception to the user-facing-copy rule for skipped work: the enable list is shared across machines.

#### Scenario: Windows-only plugin on macOS
- **WHEN** `windows-terminal` declares `platforms = ["windows"]` and a theme is applied on macOS
- **THEN** none of its hooks run and nothing about it is printed

### Requirement: Load failure
A plugin that cannot load (invalid manifest, unsupported `api`, syntax error, forbidden import, a throw or timeout during module evaluation) SHALL be reported as failed with the plugin name and cause, and the other plugins SHALL still run.

#### Scenario: Syntax error
- **WHEN** `nvim`'s `index.js` has a syntax error and `ghostty` is valid
- **THEN** `nvim` is reported as failed with the error and `ghostty` applies

#### Scenario: Endless loop at load
- **WHEN** `index.js` loops forever at the top level
- **THEN** loading stops after about 30 seconds and the plugin is reported as failed with a timeout

### Requirement: Hook order
For each remaining plugin the core SHALL call `supports(ctx)`. When it returns false the core SHALL call `reset(ctx)` if exported and report the plugin as skipped. Otherwise it SHALL call `check(ctx)` if exported, then `apply(ctx)`.

#### Scenario: Supported and healthy
- **WHEN** `supports` returns true and `check` does not throw
- **THEN** `apply` runs

#### Scenario: Unsupported theme
- **WHEN** `supports` returns false
- **THEN** `reset` runs if exported, `check` and `apply` do not run, and the plugin is reported as skipped because the theme does not support it

### Requirement: Palette fallback switch
When the manifest sets `palette = true`, the theme has no section for the plugin and the user set `palette = "never"` for it, the core SHALL treat the plugin as unsupported without calling its `supports`.

#### Scenario: Custom supports and never
- **WHEN** a plugin exports `supports() { return true }`, the theme has no section and the user set `palette = "never"`
- **THEN** `supports` is not called, `reset` runs and the plugin is skipped

### Requirement: Default supports
When a plugin does not export `supports`, it SHALL be supported when the theme has a section named after the plugin, or when the manifest sets `palette = true` and the user setting `palette` for that plugin is not `"never"`.

#### Scenario: Theme has the section
- **WHEN** the theme has a `[ghostty]` section and the plugin exports no `supports`
- **THEN** the plugin is supported

#### Scenario: Palette fallback
- **WHEN** the theme has no `[ghostty]` section, the manifest sets `palette = true` and the user has not set `palette = "never"`
- **THEN** the plugin is supported and `ctx.section` is null

#### Scenario: Palette fallback disabled
- **WHEN** the theme has no `[ghostty]` section and the user set `palette = "never"` for `ghostty`
- **THEN** the plugin is not supported and its `reset` runs

### Requirement: Hook context
Every hook SHALL receive one `ctx` object with `theme` (`id`, `appearance`), `section` (the merged plugin section or null), `palette` (all required and optional palette keys), `settings` (the user's `[<plugin-name>]` table from `themectl.toml` without the core key `palette`, or an empty object), `wallpaper` (local path or null) and `platform` (`macos`, `linux` or `windows`).

#### Scenario: Palette always complete
- **WHEN** a theme omits the optional `surface` color
- **THEN** `ctx.palette.surface` is still a color

#### Scenario: No settings
- **WHEN** the user has no settings for the plugin
- **THEN** `ctx.settings` is an empty object

#### Scenario: Theme id
- **WHEN** `catppuccin:latte` is applied
- **THEN** `ctx.theme` is `{ id: "catppuccin:latte", appearance: "light" }` and has no `family` or `variant`

### Requirement: Hook results
`supports` SHALL return a boolean. `check`, `apply` and `reset` SHALL signal failure by throwing; their return values SHALL be ignored.

#### Scenario: Non-boolean supports
- **WHEN** `supports` returns a string
- **THEN** the plugin fails with a message naming the plugin and the hook

### Requirement: Unhealthy plugin is skipped
When `check` throws, the plugin SHALL be reported as skipped with the thrown message as a warning, and SHALL NOT count as a failure.

#### Scenario: App not installed
- **WHEN** `check` throws `"ghostty is not installed"`
- **THEN** `apply` does not run, a warning names `ghostty` and the message, and the exit code is not affected by it

### Requirement: Failure isolation
When `supports`, `apply` or `reset` throws, or any hook including `check` times out, that plugin SHALL be reported as failed and all other plugins SHALL still run. Any failure SHALL make the overall result an error.

#### Scenario: One plugin fails
- **WHEN** `nvim`'s `apply` throws and `ghostty` succeeds
- **THEN** `ghostty`'s changes are kept, the error names `nvim` and its message, and the run exits non-zero

### Requirement: Parallel and isolated plugins
Plugins SHALL run in parallel. Each plugin SHALL run in its own JS runtime and SHALL NOT see globals or module state of another plugin.

#### Scenario: Global state
- **WHEN** plugin `a` sets `globalThis.x = 1`
- **THEN** `globalThis.x` is undefined in plugin `b`

### Requirement: Hook timeout
A hook that runs longer than 30 seconds SHALL be stopped and reported as timed out. API calls inside the hook SHALL NOT extend this limit.

#### Scenario: Endless loop
- **WHEN** `apply` loops forever
- **THEN** after about 30 seconds the plugin is reported as failed with a timeout, and the run finishes

### Requirement: Reported changes
For each applied plugin the core SHALL report the files whose content differs between the start and the end of the hook. A plugin that changed nothing SHALL be reported as unchanged.

#### Scenario: File written
- **WHEN** `ghostty`'s `apply` writes a new theme file
- **THEN** the output names `ghostty` and the written path

#### Scenario: Nothing changed
- **WHEN** a theme is applied twice in a row
- **THEN** the second run reports the plugin as unchanged
