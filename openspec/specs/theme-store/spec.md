# Theme Store Specification

## Purpose

Defines how themectl finds theme families, reads `theme.toml`, resolves a
`family/variant` into one theme with a full palette, and lists or picks
themes.

## Requirements

### Requirement: Theme families
A theme family SHALL be a folder `<name>/` with a `theme.toml`, found in the own `themes/` of the config root and, for names with a `[themes.<name>]` lock entry, in the cloned `themes/` of the data folder. Family names SHALL match `^[a-z0-9][a-z0-9._-]*$`. When both places hold the same name, the own family SHALL win and `doctor` SHALL warn.

#### Scenario: Own family wins
- **WHEN** `catppuccin` exists in both theme folders
- **THEN** themes resolve from the config root's copy

#### Scenario: Folder without theme.toml
- **WHEN** `themes/notes/` has no `theme.toml`
- **THEN** it is not listed as a family

#### Scenario: Cloned folder without lock entry
- **WHEN** `<data>/themes/nord/` exists but `themectl.lock` has no `[themes.nord]`
- **THEN** `nord` is not listed, `nord/dark` does not resolve, and it is not used as a wallpaper source

### Requirement: Theme file format
`theme.toml` SHALL hold `[defaults]` and one `[variants.<v>]` table per variant; an empty variant table declares a variant that inherits everything. The core SHALL know only `appearance`, `wallpaper_sources` and `palette`; every other table is a section for the plugin of the same name.

#### Scenario: Empty variant
- **WHEN** `theme.toml` has `[variants.mocha]` with no keys
- **THEN** `catppuccin/mocha` resolves with all values from `[defaults]`

#### Scenario: Invalid TOML
- **WHEN** a `theme.toml` has a syntax error
- **THEN** commands that need that family fail with the file path and the parse error, and `list` shows the other families with a warning

### Requirement: Variant merge
For each top-level key, a variant SHALL take its own value when present and the `[defaults]` value otherwise. Inside a section, each key of the variant SHALL win; arrays and nested tables SHALL be replaced whole.

#### Scenario: Section key override
- **WHEN** `[defaults.zed]` sets `theme` and `icon_theme`, and `[variants.latte.zed]` sets only `theme`
- **THEN** the resolved `zed` section has latte's `theme` and the default `icon_theme`

#### Scenario: Palette per-key override
- **WHEN** `[defaults.palette]` sets all colors and `[variants.latte.palette]` sets only `background`
- **THEN** latte's palette has its own `background` and every other color from `[defaults.palette]`

#### Scenario: Array replaced
- **WHEN** both levels set `wallpaper_sources`
- **THEN** only the variant's list is used

### Requirement: Appearance required
Every resolved variant SHALL have `appearance` set to `light` or `dark`, from the variant or `[defaults]`.

#### Scenario: Missing appearance
- **WHEN** neither level sets `appearance`
- **THEN** resolving fails with a message naming the theme id and the missing key

### Requirement: Palette required
Every resolved variant SHALL have a palette with `background`, `foreground`, `accent` and the 16 colors `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `white` and their `bright_` forms, each `#rrggbb` or `#rrggbbaa`. Unknown palette keys SHALL be ignored with a warning, so themes written for newer cores still load.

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
When the background's relative luminance is above 0.18 for a `dark` variant, or at most 0.18 for a `light` variant, the core SHALL warn but still apply the theme.

#### Scenario: Dark theme with a white background
- **WHEN** `appearance = "dark"` and `background = "#ffffff"`
- **THEN** applying works and a warning names the theme id, the background and the appearance

### Requirement: Theme listing
The store SHALL list every resolvable theme id as `family/variant`, sorted, optionally filtered by appearance. Variants that fail to resolve SHALL be left out with a warning.

#### Scenario: Filter by appearance
- **WHEN** the user lists with `--light`
- **THEN** only light variants appear

### Requirement: Random theme
A random pick SHALL choose uniformly among resolvable themes matching the requested appearance, and SHALL NOT choose the current theme when another one matches.

#### Scenario: Random dark theme
- **WHEN** the user runs `themectl set random --dark` with three dark themes, one of them current
- **THEN** one of the two others is applied

#### Scenario: Nothing matches
- **WHEN** no theme has the requested appearance
- **THEN** the command fails and suggests `themectl list`
