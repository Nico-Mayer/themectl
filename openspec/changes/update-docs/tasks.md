# Tasks

## 1. Theme docs

- [x] 1.1 Move the theme format, palette, derived colors, theme files and wallpaper rules from `README.md` to a new `docs/themes.md`, and add how to share a family (repo with `theme.toml` at the root, topic `themectl-theme`, `#:schema` line); verify the moved text is gone from the README and the example `theme.toml` passes `themectl list` from a temp config

## 2. README

- [x] 2.1 Add the install section (dist shell and PowerShell installers from the latest release, `mise use github:Nico-Mayer/themectl`, `cargo install --git`, `git` needed) and drop the branch note; verify the installer file names match `dist plan` output
- [x] 2.2 Add a quick start (install a theme family from the `themectl` org, install a plugin, `set`, optional `schedule install`) and a plugin list linking the six `themectl/<name>` repos marked "not built yet"; verify every command in it runs against a temp config, except the plugin install
- [x] 2.3 Rewrite "Coming from the Go version" as migration steps: install themes from git into `themectl.lock`, convert `themectl.toml` to `plugins = [...]` and plugin tables, link `themectl.toml`, `themectl.lock` and `shared_wallpapers/` from dotfiles, drop the `current/` folder, set the theme once per machine; verify against the steps in the dotfiles history (`gui/themectl`, `mise.toml`)
- [x] 2.4 Link `docs/themes.md` and `docs/plugins.md` from the README and `docs/plugins.md` from `docs/themes.md`; verify with a link check over the three files

## 3. Names and checks

- [x] 3.1 Set `repository` in `Cargo.toml` and the `origin` remote to `Nico-Mayer/themectl`; verify `git remote get-url origin` and `cargo metadata` show it
- [x] 3.2 Run `mise run check`; verify it passes (including the README schedule example test)

## Workflow follow-up

- Review in a subagent, then archive with `/opsx:archive`.
