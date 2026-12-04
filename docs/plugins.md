# Writing plugins

themectl itself supports no apps. Every app is a plugin: a small JavaScript
module that themectl runs when you apply a theme.

A complete example is in [`example-plugin/`](example-plugin/).
Themes give a plugin its section; see [themes.md](themes.md) for the theme
format.

## Layout

```
my-plugin/
  plugin.toml           # required
  index.js              # required, an ES module
  theme.schema.json     # optional: shape of [my-plugin] in themes
  settings.schema.json  # optional: shape of [my-plugin] in themectl.toml
```

`index.js` can import `themectl` and other files inside the plugin
directory. Nothing else can be imported.

While you work on a plugin, install its folder directly:

```sh
themectl install ./my-plugin
```

themectl remembers the path in `themectl.lock` and copies nothing, so every
`themectl set` runs your latest code. To share a plugin, push it to a git
repository and add the GitHub topic `themectl-plugin` so `themectl search`
finds it. Others install it with `themectl install <url>`; a plugin in a
subfolder of a larger repository uses `--subdir`.

## `plugin.toml`

```toml
name = "my-plugin"        # lowercase letters, digits and dashes
api = 1                   # plugin API version
description = "Theme my app"
version = "0.1.0"         # optional, shown only
platforms = ["macos", "linux"]  # optional, all by default
palette = true            # optional: can build a theme from the palette
```

These names are reserved: `system-appearance`, `wallpaper`, `appearance`,
`palette`, `plugins`, `schedule`, `defaults` and `variants`.

## Hooks

`index.js` exports `apply` and optionally `check`, `supports` and `reset`.
Each hook gets one `ctx` argument.

| Hook | Called | Result |
| --- | --- | --- |
| `supports(ctx)` | first | `true` or `false` |
| `check(ctx)` | when supported | throw to skip with a warning, e.g. app not installed |
| `apply(ctx)` | after `check` | throw to fail |
| `reset(ctx)` | when not supported | remove what `apply` wrote |

Without `supports`, a plugin is supported when the theme has a section
named after the plugin, or when `palette = true`. A user can set
`palette = "never"` in the plugin's settings to turn the palette fallback
off.

Every hook must finish within 30 seconds. A failing plugin never stops the
others.

## `ctx`

| Field | Value |
| --- | --- |
| `theme` | `{ id, appearance }`, for example `{ id: "catppuccin:latte", appearance: "light" }` |
| `section` | the theme's `[my-plugin]` section, or `null` |
| `palette` | every palette color as `#rrggbb` or `#rrggbbaa` |
| `settings` | the user's `[my-plugin]` table from `themectl.toml` |
| `wallpaper` | local path of the chosen wallpaper, or `null` |
| `platform` | `"macos"`, `"linux"` or `"windows"` |

## The `themectl` module

```js
import { paths, fs, edit, exec, which, asset, color, log } from "themectl";
```

- `paths.home`, `paths.config`, `paths.data`, `paths.cache` and
  `paths.expand("~/.config/x")`.
- `fs.read`, `fs.write`, `fs.remove`, `fs.exists`. Writes are atomic, keep
  symlinks and permissions, and skip files whose content is unchanged.
- `fs.touch(path)` sets a file's modified time to now without changing it,
  for apps that reload when their config changes. On Windows a symlink's
  own time changes, not its target's (Windows Terminal only notices that);
  on macOS and Linux the target's. A missing file is ignored. It is newer
  than the first API version, so check `typeof fs.touch === "function"`
  first.
- `edit.toml(path, changes)` and `edit.jsonc(path, changes)` change only the
  given keys and keep comments and formatting. Objects merge into tables,
  `edit.replace({...})` replaces a whole table, `null` deletes a key.
- `exec(cmd, args, { timeout })` runs a program without a shell and returns
  `{ code, stdout, stderr }`. `timeout` is in milliseconds (default 10000).
  `which(name)` returns a program's path or `null`.
- `asset(src)` returns a local path for a file in the plugin directory or an
  `https://` URL, which is downloaded once and cached.
  `asset(src, { from: "theme" })` looks for a relative file in the theme
  instead: the variant folder first (`catppuccin/latte/nvim.lua`), then the
  theme folder (`catppuccin/nvim.lua`); a theme without variants has only
  its folder. Use it for files a theme ships,
  such as a value from `ctx.section`.
- `color.mix`, `color.lighten`, `color.darken`, `color.alpha` and
  `color.luminance` work on `#rrggbb` and `#rrggbbaa` strings.
- `log.debug`, `log.info` and `log.warn` print messages tagged with the
  plugin name.

Paths given to `fs` and `edit` may start with `~` or a variable such as
`$HOME`. `fs`, `edit`, `exec` and `asset` work only inside hooks, not while
`index.js` loads.

Name generated files `themectl` so `reset` can find and remove them.

## Types

themectl writes `themectl.d.ts` into its config directory. Point your editor
at it for completion, for example with a `jsconfig.json` that includes it.

## Checking a plugin

```sh
themectl plugin check ./my-plugin
```

This validates the layout, `plugin.toml`, the schema files and the exported
hooks. It loads `index.js` but runs no hook. In CI, `--json` prints
`{ name, dir, valid, problems }`; the exit code is non-zero when there are
problems.
