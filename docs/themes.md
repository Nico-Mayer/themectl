# Writing themes

A theme is a folder with a `theme.toml`. Your own themes go in `themes/`
of the config folder (`~/.config/themectl/themes/`); installed ones live
in the data folder. A theme can have variants, such as the light and dark
versions of one color scheme.

## Theme ids

- A theme without variants is named after its folder: `everforest`.
- Each variant is `name:variant`: `catppuccin:latte`.

Theme and variant names use lowercase letters, digits, dots, underscores
and dashes. `random` is not allowed as a theme name, because
`themectl set random` picks a random theme.

## `theme.toml`

The top level of the file is the theme. A theme without variants sets
everything there:

```toml
#:schema https://raw.githubusercontent.com/Nico-Mayer/themectl/main/schemas/theme.schema.json
appearance = "dark"

[palette]
background = "#272e33"
foreground = "#d3c6aa"
accent = "#a7c080"
black = "#414b50"
red = "#e67e80"
green = "#a7c080"
yellow = "#dbbc7f"
blue = "#7fbbb3"
magenta = "#d699b6"
cyan = "#83c092"
white = "#d3c6aa"
bright_black = "#859289"
bright_red = "#e67e80"
bright_green = "#a7c080"
bright_yellow = "#dbbc7f"
bright_blue = "#7fbbb3"
bright_magenta = "#d699b6"
bright_cyan = "#83c092"
bright_white = "#d3c6aa"

[ghostty]                   # a section for the ghostty plugin
theme = "Everforest Dark Hard"
```

A theme with variants declares one `[variants.<name>]` table per variant.
The top level then holds what all variants share and is not a theme by
itself. A variant takes each top-level key from itself or from the top
level; inside a table such as `palette`, each key of the variant wins and
the rest comes from the top level. An empty variant table inherits
everything.

```toml
#:schema https://raw.githubusercontent.com/Nico-Mayer/themectl/main/schemas/theme.schema.json
appearance = "dark"

[palette]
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

[ghostty]
theme = "Catppuccin Mocha"

[variants.mocha]            # empty: inherits everything

[variants.latte]
appearance = "light"
ghostty = { theme = "Catppuccin Latte" }

[variants.latte.palette]    # only these colors change
background = "#eff1f5"
foreground = "#4c4f69"
```

This file declares `catppuccin:mocha` and `catppuccin:latte`. The
`#:schema` line lets editors check the file.

## Appearance and palette

Every theme needs `appearance = "light"` or `"dark"` and a full palette:
`background`, `foreground`, `accent` and the 16 colors `black` to `white`
and `bright_black` to `bright_white`. themectl warns when the background
does not look like the appearance says.

`surface`, `border`, `muted`, `comment`, `selection`, `cursor` and
`accent_foreground` are optional; themectl derives them when missing.
Other keys in the palette only cause a warning.

## Plugin sections

Every other table, such as `[ghostty]`, belongs to the plugin with that
name. Its keys are up to the plugin; the generated schema describes them
once the plugin is installed. A plugin without a section in the theme can
still build its theme from the palette.

Files next to `theme.toml` or in a variant folder (`latte/nvim.lua`) are
available to plugins: a relative path in a section is looked up in the
variant folder first, then in the theme folder.

## Wallpapers

themectl picks a random wallpaper on `set`, never the current one, from:

- the variant's `wallpaper/` folder, for example `catppuccin/latte/wallpaper/`;
- the theme's `wallpaper/` folder, for example `catppuccin/wallpaper/`.

In the theme's `wallpaper/` folder, images in `light/` or `dark/` are only
used for themes with that appearance; images at the top level fit every
theme. A theme only uses its own images, so a theme repository brings
everything it needs. `.jpg`, `.jpeg` and `.png` work everywhere, `.heic`
on macOS only.

## Sharing a theme

Push the theme to a git repository with `theme.toml` at its root. Others
install it with `themectl install <url>`; the theme is named after the
repository unless they pass `--name`. Add the GitHub topic
`themectl-theme` so `themectl search` finds it. The themes in the
[`themectl`](https://github.com/themectl) organization are examples.

## Coming from `[defaults]`

Older theme files put the shared values in `[defaults]`. themectl now
stops with an error for such a file. To update it, move every key of
`[defaults]` to the top level (`[defaults.palette]` becomes `[palette]`),
remove `wallpaper_sources`, and copy the images it pointed to into the
theme's `wallpaper/` folder.

To write a plugin for your own app, see [plugins.md](plugins.md).
