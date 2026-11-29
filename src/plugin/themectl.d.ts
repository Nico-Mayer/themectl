// Types for themectl plugins (plugin API 1). Written by themectl; do not edit.

/** The value every hook receives. */
interface ThemectlContext {
  theme: { family: string; variant: string; appearance: "light" | "dark" };
  /** The theme's merged section for this plugin, or null when it has none. */
  section: Record<string, unknown> | null;
  /** Every palette color as #rrggbb or #rrggbbaa; optional colors are derived. */
  palette: ThemectlPalette;
  /** The user's [<plugin-name>] table from themectl.toml. */
  settings: Record<string, unknown>;
  /** Local path of the wallpaper the core chose, or null. */
  wallpaper: string | null;
  platform: "macos" | "linux" | "windows";
}

interface ThemectlPalette {
  background: string;
  foreground: string;
  accent: string;
  black: string;
  red: string;
  green: string;
  yellow: string;
  blue: string;
  magenta: string;
  cyan: string;
  white: string;
  bright_black: string;
  bright_red: string;
  bright_green: string;
  bright_yellow: string;
  bright_blue: string;
  bright_magenta: string;
  bright_cyan: string;
  bright_white: string;
  surface: string;
  border: string;
  muted: string;
  comment: string;
  selection: string;
  cursor: string;
  accent_foreground: string;
}

declare module "themectl" {
  export const paths: {
    readonly home: string;
    readonly config: string;
    readonly data: string;
    readonly cache: string;
    /** Expands a leading ~ and $VAR, ${VAR} (and %VAR% on Windows). Throws on unset variables. */
    expand(path: string): string;
  };

  /** Paths may start with ~ or a variable. Only usable inside hooks. */
  export const fs: {
    read(path: string): string;
    /** Atomic; keeps symlinks and permissions; skips unchanged content. */
    write(path: string, content: string): void;
    remove(path: string): void;
    exists(path: string): boolean;
    /**
     * Sets the modified time to now without changing content; a missing path is
     * ignored. On Windows a symlink's own time changes, elsewhere its target's.
     * Feature-detect with `typeof fs.touch === "function"`.
     */
    touch(path: string): void;
  };

  /** Keeps comments, formatting and line endings. Only usable inside hooks. */
  export const edit: {
    /** Objects merge into tables, edit.replace() replaces a table, null deletes. */
    toml(path: string, changes: Record<string, unknown>): void;
    jsonc(path: string, changes: Record<string, unknown>): void;
    replace<T extends object>(value: T): T;
  };

  /** Runs a program without a shell. Timeout in milliseconds, default 10000. */
  export function exec(
    cmd: string,
    args?: string[],
    options?: { timeout?: number },
  ): { code: number; stdout: string; stderr: string };

  export function which(name: string): string | null;

  /**
   * A relative file or an https:// URL (downloaded once, cached). Returns a local path.
   * Relative files come from the plugin directory, or with { from: "theme" } from the
   * variant folder, then the family folder.
   */
  export function asset(src: string, options?: { from?: "plugin" | "theme" }): string;

  export const color: {
    mix(a: string, b: string, t: number): string;
    lighten(color: string, amount: number): string;
    darken(color: string, amount: number): string;
    alpha(color: string, alpha: number): string;
    luminance(color: string): number;
  };

  export const log: {
    debug(message: string): void;
    info(message: string): void;
    warn(message: string): void;
  };
}
