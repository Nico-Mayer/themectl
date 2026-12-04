# Theme Store Specification

## Purpose

Defines how themectl finds themes, reads `theme.toml`, resolves a theme id
into one theme with a full palette, and lists or picks
themes.

## Requirements

### Requirement: Theme file format
The top level of `theme.toml` SHALL hold the theme. A file without `[variants]` SHALL declare one theme. A file with `[variants.<v>]` tables SHALL declare one theme per variant, and its top level SHALL hold the values the variants share; an empty variant table inherits everything. The core SHALL know only `appearance` and `palette`; every other table is a section for the plugin of the same name. A file with a `[defaults]` table SHALL fail with a message to move its keys to the top level.

#### Scenario: Theme without variants
- **WHEN** `theme.toml` sets `appearance`, `[palette]` and `[ghostty]` at the top level and has no `[variants]`
- **THEN** one theme resolves with those values

#### Scenario: Empty variant
- **WHEN** `theme.toml` has `[variants.mocha]` with no keys
- **THEN** `catppuccin:mocha` resolves with all values from the top level

#### Scenario: Empty variants table
- **WHEN** `theme.toml` has a `[variants]` table with no entries
- **THEN** it declares no theme, and `list` warns that the theme has no variants

#### Scenario: Old format
- **WHEN** a `theme.toml` has `[defaults]`
- **THEN** commands that need that theme fail with the file path and a message to move the keys of `[defaults]` to the top level, and `list` shows the other themes with a warning

#### Scenario: Invalid TOML
- **WHEN** a `theme.toml` has a syntax error
- **THEN** commands that need that theme fail with the file path and the parse error, and `list` shows the other themes with a warning

### Requirement: Variant merge
For each top-level key, a variant SHALL take its own value when present and the top-level value otherwise. Inside a section, each key of the variant SHALL win; arrays and nested tables SHALL be replaced whole.

#### Scenario: Section key override
- **WHEN** the top-level `[zed]` sets `theme` and `icon_theme`, and `[variants.latte.zed]` sets only `theme`
- **THEN** the resolved `zed` section has latte's `theme` and the top-level `icon_theme`

#### Scenario: Palette per-key override
- **WHEN** the top-level `[palette]` sets all colors and `[variants.latte.palette]` sets only `background`
- **THEN** latte's palette has its own `background` and every other color from the top-level `[palette]`

#### Scenario: Array replaced
- **WHEN** the top-level `[nvim]` and `[variants.latte.nvim]` both set the array `plugins`
- **THEN** only the variant's list is used

### Requirement: Appearance required
Every resolved theme SHALL have `appearance` set to `light` or `dark`, from the variant or the top level.

#### Scenario: Missing appearance
- **WHEN** neither the variant nor the top level sets `appearance`
- **THEN** resolving fails with a message naming the theme id and the missing key

### Requirement: Palette required
Every resolved theme SHALL have a palette with `background`, `foreground`, `accent` and the 16 colors `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white` and their `bright_` forms, each `#rrggbb` or `#rrggbbaa`. Unknown palette keys SHALL be ignored with a warning, so themes written for newer cores still load.

#### Scenario: Missing color
- **WHEN** the merged palette has no `bright_red`
- **THEN** resolving fails with a message naming the theme id and `bright_red`

#### Scenario: Invalid color
- **WHEN** `accent = "teal"`
- **THEN** resolving fails with a message naming the key and the value

#### Scenario: Unknown palette key
- **WHEN** the palette has `bright_whte`
- **THEN** the theme resolves and a warning names the theme id and `bright_whte`

### Requirement: Derived palette colors
The core SHALL fill missing optional colors: `surface` = mix(background, foreground, 0.08), `border` = mix(background, foreground, 0.15), `muted` = mix(foreground, background, 0.4), `comment` = `bright_black`, `selection` = mix(background, accent, 0.25), `cursor` = `foreground`, `accent_foreground` = whichever of `background` and `foreground` contrasts more with `accent`. Colors the theme sets SHALL be kept.

#### Scenario: Derived cursor
- **WHEN** the palette has no `cursor`
- **THEN** `ctx.palette.cursor` equals `foreground`

#### Scenario: Own value kept
- **WHEN** the palette sets `surface = "#111111"`
- **THEN** `ctx.palette.surface` is `#111111`

### Requirement: Appearance and background agree
When the background's relative luminance is above 0.18 for a `dark` theme, or at most 0.18 for a `light` theme, the core SHALL warn but still apply the theme.

#### Scenario: Dark theme with a white background
- **WHEN** `appearance = "dark"` and `background = "#ffffff"`
- **THEN** applying works and a warning names the theme id, the background and the appearance

### Requirement: Theme listing
The store SHALL list every resolvable theme id, sorted, optionally filtered by appearance. Themes that fail to resolve SHALL be left out with a warning.

#### Scenario: Filter by appearance
- **WHEN** the user lists with `--light`
- **THEN** only light themes appear

#### Scenario: Both id forms
- **WHEN** `everforest` has no variants and `catppuccin` has `latte` and `mocha`
- **THEN** the list holds `catppuccin:latte`, `catppuccin:mocha` and `everforest`

### Requirement: Random theme
A random pick SHALL choose uniformly among resolvable themes matching the requested appearance, and SHALL NOT choose the current theme when another one matches.

#### Scenario: Random dark theme
- **WHEN** the user runs `themectl set random --dark` with three dark themes, one of them current
- **THEN** one of the two others is applied

#### Scenario: Nothing matches
- **WHEN** no theme has the requested appearance
- **THEN** the command fails and suggests `themectl list`

### Requirement: Theme ids
A theme without variants SHALL have the id `<name>`; each variant SHALL have the id `<name>:<variant>`. Every command, `[schedule]` and `state.toml` SHALL use this form and split an id only at its first `:`. An id of another form SHALL fail with a message naming the id and suggesting `themectl list`.

#### Scenario: Theme without variants
- **WHEN** `themes/everforest/theme.toml` has no `[variants]`
- **THEN** `everforest` resolves

#### Scenario: Variant
- **WHEN** `themes/catppuccin/theme.toml` has `[variants.latte]`
- **THEN** `catppuccin:latte` resolves

#### Scenario: Old id form
- **WHEN** the user runs `themectl set catppuccin/latte`
- **THEN** nothing is applied and the message names `catppuccin/latte` and suggests `themectl list`

#### Scenario: Name of a theme with variants
- **WHEN** the user runs `themectl set catppuccin` and catppuccin has variants
- **THEN** nothing is applied and the message lists its variant ids

#### Scenario: Variant of a theme without variants
- **WHEN** the user runs `themectl set everforest:dark`
- **THEN** nothing is applied and the message says everforest has no variants and suggests `everforest`

### Requirement: Theme folders
A theme SHALL be a folder `<name>/` with a `theme.toml`, found in the own `themes/` of the config root and, for names with a `[themes.<name>]` lock entry, in the cloned `themes/` of the data folder. Theme names SHALL match `^[a-z0-9][a-z0-9._-]*$` and SHALL NOT be `random`; other folders SHALL be skipped with a warning. When both places hold the same name, the own theme SHALL win and `doctor` SHALL warn.

#### Scenario: Own theme wins
- **WHEN** `catppuccin` exists in both theme folders
- **THEN** themes resolve from the config root's copy

#### Scenario: Folder without theme.toml
- **WHEN** `themes/notes/` has no `theme.toml`
- **THEN** it is not listed as a theme

#### Scenario: Cloned folder without lock entry
- **WHEN** `<data>/themes/nord/` exists but `themectl.lock` has no `[themes.nord]`
- **THEN** `nord` is not listed and `nord:dark` does not resolve

#### Scenario: Reserved name
- **WHEN** `themes/random/` has a `theme.toml`
- **THEN** it is not listed and `list` warns that `random` is not allowed as a theme name
