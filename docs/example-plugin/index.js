import { color, edit, fs, paths } from "themectl";

function configDir(ctx) {
  return paths.expand(ctx.settings.config_dir ?? "~/.config/example-terminal");
}

export function apply(ctx) {
  const colors = ctx.section ?? fromPalette(ctx.palette);
  const lines = Object.entries(colors).map(([key, value]) => `${key} = "${value}"`);
  fs.write(`${configDir(ctx)}/themes/themectl.toml`, lines.join("\n") + "\n");
  edit.toml(`${configDir(ctx)}/config.toml`, { theme: "themectl" });
}

export function reset(ctx) {
  const dir = configDir(ctx);
  fs.remove(`${dir}/themes/themectl.toml`);
  if (fs.exists(`${dir}/config.toml`)) {
    edit.toml(`${dir}/config.toml`, { theme: null });
  }
}

function fromPalette(p) {
  return {
    background: p.background,
    foreground: p.foreground,
    cursor: p.cursor,
    selection: color.alpha(p.selection, 0.5),
  };
}
