const n = globalThis.__themectl_native;
const REPLACE = "__themectl_replace__";

export const paths = Object.freeze({
  home: n.home,
  config: n.config,
  data: n.data,
  cache: n.cache,
  expand: (path) => n.expand(String(path)),
});

export const fs = Object.freeze({
  read: (path) => n.fsRead(String(path)),
  write: (path, content) => n.fsWrite(String(path), String(content)),
  remove: (path) => n.fsRemove(String(path)),
  exists: (path) => n.fsExists(String(path)),
  touch: (path) => n.fsTouch(String(path)),
});

export const edit = Object.freeze({
  toml: (path, changes) => n.editToml(String(path), JSON.stringify(changes)),
  jsonc: (path, changes) => n.editJsonc(String(path), JSON.stringify(changes)),
  replace: (value) => ({ [REPLACE]: value }),
});

export function exec(cmd, args = [], options = {}) {
  const out = n.exec(String(cmd), JSON.stringify(args.map(String)), options.timeout ?? -1);
  return JSON.parse(out);
}

export function which(name) {
  return n.which(String(name)) ?? null;
}

export function asset(src, options = {}) {
  return n.asset(String(src), options.from === "theme");
}

export const color = Object.freeze({
  mix: (a, b, t) => n.mix(String(a), String(b), Number(t)),
  lighten: (c, amount) => n.lighten(String(c), Number(amount)),
  darken: (c, amount) => n.darken(String(c), Number(amount)),
  alpha: (c, a) => n.alpha(String(c), Number(a)),
  luminance: (c) => n.luminance(String(c)),
});

export const log = Object.freeze({
  debug: (message) => n.log(0, String(message)),
  info: (message) => n.log(1, String(message)),
  warn: (message) => n.log(2, String(message)),
});
