# themectl

Manage and apply themes across your tools with one command.

This branch is a rewrite in Rust, and nothing on it is usable yet. The
working Go version is on `main`.

## Plugins

App support comes from plugins. See [docs/plugins.md](docs/plugins.md) to
write one, and check it with:

```sh
themectl plugin check ./my-plugin
```
