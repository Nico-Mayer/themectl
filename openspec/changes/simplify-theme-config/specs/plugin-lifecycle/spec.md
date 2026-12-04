## MODIFIED Requirements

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
