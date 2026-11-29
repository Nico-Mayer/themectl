# themectl

Apply one theme across your tools with one command. A theme is a
`family/variant` such as `catppuccin/latte`; themectl hands it to every
enabled plugin and builtin in one parallel pass.

This branch is a rewrite in Rust. The Go version is on `main`.

## Usage

```sh
themectl list                       # list themes (ls); --light, --dark, --json
themectl set <theme>                # apply a theme (use, apply)
themectl set                        # pick a theme in a list
themectl set random --dark          # apply a random theme
themectl current                    # show the current theme; --json
themectl refresh                    # apply the current theme again
themectl wallpaper                  # pick a wallpaper of the current theme
themectl wallpaper set --random     # random wallpaper of the current theme
themectl wallpaper set <file>       # use your own image
themectl wallpaper list [theme]     # list a theme's wallpapers
themectl doctor                     # folders, settings and plugin status; --json
themectl cache clear                # delete downloaded assets
themectl completions <shell>        # bash, zsh, fish, powershell, elvish
themectl install <url>              # install a theme or plugin from git
themectl install ./my-plugin        # use a local plugin folder
themectl uninstall <name>           # remove it; --theme or --plugin if both exist
themectl update [name]              # move installs to their newest commit
themectl sync                       # install everything in themectl.lock
themectl search [words]             # find themes and plugins on GitHub
themectl plugin list                # builtins and installed plugins; --json
themectl plugin check <dir>         # check a plugin without running it
themectl schedule install           # switch light and dark by time of day
themectl schedule status            # job, slots and the last error
themectl schedule uninstall         # stop switching
```

`-v` shows what each plugin changed. Pickers only open in a terminal;
in scripts, pass the theme or file.

## Folders

| Folder | Holds | Dotfiles |
| --- | --- | --- |
| `~/.config/themectl` | your `themes/`, `themectl.toml`, `themectl.lock`, `shared_wallpapers/`, generated `schemas/` and `themectl.d.ts` | yes, but ignore `schemas/` and `themectl.d.ts` |
| `~/.local/share/themectl` (Windows: `%LOCALAPPDATA%\themectl`) | installed `plugins/` and `themes/`, `state.toml` (current theme and wallpaper), `auto.log` | no |

`THEMECTL_CONFIG_DIR`, `THEMECTL_DATA_DIR` and `THEMECTL_CACHE_DIR` move
these folders, for example for a portable setup.

## Installing

`themectl install <url>` takes an `https://` git url. A repository with
`theme.toml` at its root is a theme family, one with `plugin.toml` a
plugin; `--subdir` picks a plugin folder inside a larger repository.
Themes are named after the repository (`--name` to choose another),
plugins after their `plugin.toml`. Before a plugin is installed, themectl
shows what it is and asks, because plugins run code with your rights; in
scripts, pass `--yes`.

Every install is pinned to a commit in `themectl.lock`. Keep that file in
your dotfiles: on a new machine, `themectl sync` installs exactly the same
commits, and `themectl update` moves everything to the newest commit.
Folders in the data folder without an entry in `themectl.lock` are not
loaded; `themectl doctor` lists them. `file://` urls work too, but only on
the machine that has that path.

To find themes and plugins, `themectl search` lists GitHub repositories
with the topic `themectl-theme` or `themectl-plugin`. Set `GITHUB_TOKEN` if
GitHub limits your searches.

## Themes

Each family is a folder in `themes/` with a `theme.toml`: `[defaults]`
plus one `[variants.<name>]` table per variant. A variant takes each
top-level key from itself or from `[defaults]`; inside a table, each key of
the variant wins. Every variant needs an `appearance` and a full palette.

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

`surface`, `border`, `muted`, `comment`, `selection`, `cursor` and
`accent_foreground` are optional; themectl derives them when missing. A
plugin without a section in the theme can still build its theme from the
palette. Set `palette = "never"` in its settings to turn that off.

Files next to `theme.toml` or in a variant folder (`latte/nvim.lua`) are
available to plugins.

## Wallpapers

themectl picks a random wallpaper on `set`, never the current one, from:

- the variant's `wallpaper/` folder, for example `catppuccin/latte/wallpaper/`;
- the family's `wallpaper/` folder;
- each `wallpaper_sources` entry: a theme id like `nord/polar`, or a folder
  name in `shared_wallpapers/`.

In the family folder and in sources, images in `light/` or `dark/` are
only used for variants with that appearance; images at the top level fit
every variant. `.jpg`, `.jpeg` and `.png` work everywhere, `.heic` on
macOS only.

## Settings

`themectl.toml` is optional.

```toml
#:schema schemas/settings.schema.json
plugins = ["ghostty", "wallpaper", "system-appearance"]   # omit to run all

[ghostty]                  # settings for one plugin
config_dir = "~/.config/ghostty"
palette = "never"          # no theme built from the palette
```

## Schedule

themectl can switch to a light theme in the morning and a dark theme in
the evening. Add `[schedule]` to `themectl.toml`:

```toml
[schedule]
light = { at = "07:00", theme = "random" }
dark = { at = "19:00", theme = ["tokyo-night/storm", "nord/night"] }
```

`at` is a local time as `HH:MM`. `theme` is a theme id, `random` (any
theme with the slot's appearance) or a list to pick from. Then run
`themectl schedule install` once per machine. It registers a job that runs
`themectl auto` every 5 minutes and at login: launchd on macOS, Task
Scheduler on Windows, a systemd user timer on Linux.

- The switch happens within 5 minutes of `at`, also after sleep or a
  restart.
- A theme you `set` by hand stays until the next slot starts.
- `auto` prints nothing; switches and errors go to `auto.log` in the data
  folder. `themectl schedule status` shows the job, both slots and the
  last error.
- The job runs the binary that installed it. After you move or upgrade
  themectl, run `themectl schedule install` again; `status` warns when
  the binary is missing.
- The job does not see `THEMECTL_*_DIR` variables from your shell.
- On Linux, plugins that talk to the desktop (`hyprctl`, `swww`) need
  your session's variables such as `WAYLAND_DISPLAY` in the systemd user
  manager. Run `dbus-update-activation-environment --systemd --all` when
  your session starts, if it does not do that already.
- On macOS, allow themectl to control System Events when asked, or the
  appearance cannot switch in the background.

## Builtins

On macOS and Windows, `system-appearance` switches the OS between light and
dark mode, and `wallpaper` sets the desktop picture. Both only change
something when the OS is not already in that state. On Linux, use a
plugin for this. On macOS the first run asks whether themectl may control
System Events; allow it in System Settings > Privacy & Security >
Automation.

## Coming from the Go version

- Add a `[palette]` to every theme family.
- App sections such as `[defaults.zed]` need a matching plugin.
- Family folder names must use lowercase letters, digits, dots,
  underscores and dashes; rename others.
- The current theme now lives in the data folder, so set it once per
  machine.

## Plugins

App support comes from plugins. See [docs/plugins.md](docs/plugins.md) to
write one, and check it with `themectl plugin check ./my-plugin`.
