# themectl

Apply one theme across your tools with one command. A theme id is a name
such as `everforest`, or `name:variant` such as `catppuccin:latte` for a
theme with variants; themectl hands the theme to every enabled plugin and
builtin in one parallel pass.

## Install

macOS and Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Nico-Mayer/themectl/releases/latest/download/themectl-installer.sh | sh
```

Windows (PowerShell):

```powershell
irm https://github.com/Nico-Mayer/themectl/releases/latest/download/themectl-installer.ps1 | iex
```

With [mise](https://mise.jdx.dev): `mise use -g github:Nico-Mayer/themectl`.
From source: `cargo install --git https://github.com/Nico-Mayer/themectl`.

Installing themes and plugins needs `git`.

## Quick start

```sh
themectl install https://github.com/themectl/catppuccin   # a theme
themectl install https://github.com/themectl/ghostty      # a plugin for your app
themectl list                                             # see the themes
themectl set catppuccin:mocha                             # apply one
themectl schedule enable                                  # optional: light by day, dark at night
```

The schedule needs a `[schedule]` table first; see [Schedule](#schedule).

## Usage

```sh
themectl list                       # list themes (ls); --light, --dark, --json
themectl set <theme>                # apply a theme
themectl set                        # pick a theme in a list
themectl set random --dark          # apply a random theme
themectl current                    # show the current theme; --json
themectl refresh                    # apply the current theme again
themectl wallpaper set              # pick a wallpaper of the current theme
themectl wallpaper set random       # random wallpaper of the current theme
themectl wallpaper set <file>       # use your own image
themectl wallpaper list [theme]     # list a theme's wallpapers (ls); --json
themectl doctor                     # folders, settings and plugin status; --json
themectl cache clear                # delete downloaded assets
themectl completions <shell>        # bash, zsh, fish, powershell, elvish
themectl install <url>              # install a theme or plugin from git
themectl install ./my-plugin        # use a local plugin folder
themectl uninstall <name>           # remove it (rm); --theme or --plugin if both exist
themectl update [name]              # move installs to their newest commit
themectl sync                       # install everything in themectl.lock
themectl search [words]             # find themes and plugins on GitHub; --json
themectl plugin list                # builtins and installed plugins (ls); --json
themectl plugin check <dir>         # check a plugin without running it; --json
themectl schedule enable            # switch light and dark by time of day
themectl schedule status            # job, slots and the last error; --json
themectl schedule disable           # stop switching
```

`-v` shows what each plugin changed. Pickers only open in a terminal;
in scripts, pass the theme or file.

## Folders

| Folder | Holds | Dotfiles |
| --- | --- | --- |
| `~/.config/themectl` | your `themes/`, `themectl.toml`, `themectl.lock`, generated `schemas/` and `themectl.d.ts` | yes, but ignore `schemas/` and `themectl.d.ts` |
| `~/.local/share/themectl` (Windows: `%LOCALAPPDATA%\themectl`) | installed `plugins/` and `themes/`, `state.toml` (current theme and wallpaper), `auto.log` | no |

`THEMECTL_CONFIG_DIR`, `THEMECTL_DATA_DIR` and `THEMECTL_CACHE_DIR` move
these folders, for example for a portable setup.

## Installing themes and plugins

`themectl install <url>` takes an `https://` git url. A repository with
`theme.toml` at its root is a theme, one with `plugin.toml` a
plugin; `--subdir` picks a plugin folder inside a larger repository.
Themes are named after the repository (`--name` to choose another),
plugins after their `plugin.toml`. Before a plugin is installed, themectl
shows what it is and asks, because plugins run code with your rights; in
scripts, pass `--yes`.

Every install is pinned to a commit in `themectl.lock`. Keep that file in
your dotfiles: on a new machine, `themectl sync` installs exactly the same
commits, and `themectl update` moves everything to the newest commit.
Both fetch their entries in parallel. A fetch stops when no data arrives
for 120 seconds; that entry is reported as failed and the others continue.
Folders in the data folder without an entry in `themectl.lock` are not
loaded; `themectl doctor` lists them. `file://` urls work too, but only on
the machine that has that path.

Slow steps, such as a download, show a spinner. It is drawn on stderr and
only in a terminal, so the output that scripts read does not change.

To find themes and plugins, `themectl search` lists GitHub repositories
with the topic `themectl-theme` or `themectl-plugin`. Set `GITHUB_TOKEN` if
GitHub limits your searches. To write your own theme, see
[docs/themes.md](docs/themes.md).

## Settings

`themectl.toml` is optional.

```toml
#:schema schemas/settings.schema.json
plugins = ["ghostty", "wallpaper", "system-appearance"]   # omit to run all

[ghostty]                  # settings for one plugin
config_dir = "~/.config/ghostty"
palette = "never"          # no theme built from the palette
```

A plugin without a section in the theme builds its theme from the
palette; `palette = "never"` turns that off for one plugin.

## Schedule

themectl can switch to a light theme in the morning and a dark theme in
the evening. Add `[schedule]` to `themectl.toml`:

```toml
[schedule]
light = { at = "07:00", theme = "random" }
dark = { at = "19:00", theme = ["tokyo-night:storm", "nord:night"] }
```

`at` is a local time as `HH:MM`. `theme` is a theme id (`name` or
`name:variant`), `random` (any theme with the slot's appearance) or a
list to pick from. Then run
`themectl schedule enable` once per machine. It registers a job that runs
`themectl auto` every 5 minutes and at login: launchd on macOS, Task
Scheduler on Windows, a systemd user timer on Linux.

- The switch happens within 5 minutes of `at`, also after sleep or a
  restart.
- A theme you `set` by hand stays until the next slot starts.
- `auto` prints nothing; switches and errors go to `auto.log` in the data
  folder. `themectl schedule status` shows the job, both slots and the
  last error.
- The job runs the binary that enabled it. After you move or upgrade
  themectl, run `themectl schedule enable` again; `status` warns when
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

## Plugins

themectl itself supports no apps; every app is a plugin. These live in the
[`themectl`](https://github.com/themectl) organization:

| Plugin | Platforms | Status |
| --- | --- | --- |
| [ghostty](https://github.com/themectl/ghostty) | macOS, Linux | not built yet |
| [helix](https://github.com/themectl/helix) | all | not built yet |
| [zed](https://github.com/themectl/zed) | all | not built yet |
| [windows-terminal](https://github.com/themectl/windows-terminal) | Windows | not built yet |
| [yazi](https://github.com/themectl/yazi) | all | not built yet |
| [eza](https://github.com/themectl/eza) | all | not built yet |

They never edit your own config files: each writes its own `themectl` file,
and you point your config at it once. To write a plugin, see
[docs/plugins.md](docs/plugins.md).

## Upgrading from themectl 1.x

The theme format and theme ids changed.

1. Upgrade themectl on every machine before you run `themectl update` or
   `themectl sync`. `themectl.lock` is shared through your dotfiles, and
   an older themectl cannot read themes in the new format.
2. Update your own themes as described in
   [docs/themes.md](docs/themes.md#coming-from-defaults): no `[defaults]`,
   no `wallpaper_sources`.
3. `shared_wallpapers/` is no longer used. Move the images you want into
   the `wallpaper/` folder of your own themes.
4. Theme ids use `:`: `catppuccin/latte` is now `catppuccin:latte`.
   Rewrite the ids in `[schedule]`, then run `themectl set` once.
5. `themectl list --json` prints `{ id, appearance, current }`; split `id`
   at `:` if you need the theme and variant names.

## Coming from the Go version

1. Install themectl as above; it replaces the Go binary.
2. In `themectl.toml`, rename `integrations = [...]` to
   `plugins = [...]`, drop the per-app path settings, and change the
   schema line to `#:schema schemas/settings.schema.json`.
3. Rewrite every theme in the current format (see
   [docs/themes.md](docs/themes.md)): the shared keys at the top level,
   variants in `[variants.<name>]`, a `[palette]`, and the theme's own
   images in its `wallpaper/` folder. Rename theme folders that use other
   characters than lowercase letters, digits, dots, underscores and
   dashes.
4. Push shared themes to git repositories and install them with
   `themectl install <url>`; this writes `themectl.lock`.
5. Keep `themectl.toml` and `themectl.lock` in your dotfiles on every OS;
   ignore `schemas/` and `themectl.d.ts`.
6. Delete the old `current/` folder; themectl no longer uses it.
7. On each machine, run `themectl sync`, then `themectl set` once: the
   current theme now lives in the data folder.

App sections such as `[zed]` work again once the matching plugin is
installed.
