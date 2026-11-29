# Writing themes

A theme family is a folder with a `theme.toml`. Your own families go in
`themes/` of the config folder (`~/.config/themectl/themes/`); installed
ones live in the data folder. Each variant of a family is one theme, named
`family/variant`, for example `catppuccin/latte`.

## `theme.toml`

`[defaults]` holds what all variants share, and each `[variants.<name>]`
table declares one variant. A variant takes each top-level key from itself
or from `[defaults]`; inside a table such as `palette`, each key of the
variant wins and the rest comes from `[defaults]`. An empty variant table
inherits everything.

```toml
#:schema https://raw.githubusercontent.com/Nico-Mayer/themectl/main/schemas/theme.schema.json
[defaults]
appearance = "dark"

[defaults.palette]
background = "#1e1e2e"
foreground = "#cdd6f4"
accent = "#cba6f7"
black = "#45475a"
red = "#f38ba8"
green = "#a6e3a1"
yellow = "#f9e2af"
blue = "#89b4fa"
magenta = "#f5c2e7"
cyan = "#94e2d5"
white = "#bac2de"
bright_black = "#585b70"
bright_red = "#f38ba8"
bright_green = "#a6e3a1"
bright_yellow = "#f9e2af"
bright_blue = "#89b4fa"
bright_magenta = "#f5c2e7"
bright_cyan = "#94e2d5"
bright_white = "#a6adc8"

[defaults.ghostty]          # a section for the ghostty plugin
theme = "Catppuccin Mocha"

[variants.mocha]            # empty: inherits everything

[variants.latte]
appearance = "light"

[variants.latte.palette]    # only these colors change
background = "#eff1f5"
foreground = "#4c4f69"
```

The `#:schema` line lets editors check the file. Family and variant names
use lowercase letters, digits, dots, underscores and dashes.

## Appearance and palette

Every variant needs `appearance = "light"` or `"dark"` and a full palette:
`background`, `foreground`, `accent` and the 16 colors `black` to `white`
and `bright_black` to `bright_white`. themectl warns when the background
does not look like the appearance says.

`surface`, `border`, `muted`, `comment`, `selection`, `cursor` and
`accent_foreground` are optional; themectl derives them when missing.
Other keys in the palette only cause a warning.

## Plugin sections

Every other table, such as `[defaults.ghostty]`, belongs to the plugin
with that name. Its keys are up to the plugin; the generated schema
describes them once the plugin is installed. A plugin without a section in
the theme can still build its theme from the palette.

Files next to `theme.toml` or in a variant folder (`latte/nvim.lua`) are
available to plugins: a relative path in a section is looked up in the
variant folder first, then in the family folder.

## Wallpapers

themectl picks a random wallpaper on `set`, never the current one, from:

- the variant's `wallpaper/` folder, for example `catppuccin/latte/wallpaper/`;
- the family's `wallpaper/` folder;
- each `wallpaper_sources` entry: a theme id like `nord/polar`, or a folder
  name in `shared_wallpapers/` of the config folder.

In the family folder and in sources, images in `light/` or `dark/` are
only used for variants with that appearance; images at the top level fit
every variant. `.jpg`, `.jpeg` and `.png` work everywhere, `.heic` on
macOS only.

## Sharing a family

Push the family to a git repository with `theme.toml` at its root. Others
install it with `themectl install <url>`; the family is named after the
repository unless they pass `--name`. Add the GitHub topic
`themectl-theme` so `themectl search` finds it. The families in the
[`themectl`](https://github.com/themectl) organization are examples.

To write a plugin for your own app, see [plugins.md](plugins.md).
