# Design

## Context

Manually tested on Windows 11 with `settings.json` as a symlink into
dotfiles: setting the modified time on the link makes Windows Terminal
reload; setting it on the target (what `std::fs::File::set_modified` does
after a normal open, which follows symlinks) does not. A fragment change
alone never reloads.

## Goals / Non-Goals

**Goals:**
- Windows: touch the path itself, never a symlink's target (the tested
  need).
- No new dependency.

**Non-Goals:**
- Creating files (`touch` in a shell creates; this one does not).
- Setting a chosen time.
- Link-itself behavior on macOS and Linux: no plugin needs it, and file
  watchers there (inotify, kqueue) usually watch the target, so following
  the link is the safer default.

## Decisions

**std only.** Windows: open with `OpenOptions` plus `OpenOptionsExt`:
`access_mode(FILE_WRITE_ATTRIBUTES)` (works on read-only files) and
`custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)` (opens the link, not the
target), then `File::set_modified(SystemTime::now())`. The access time is
not touched. Prototyped: the link's time moves, the target's time and
content stay, a read-only target works. macOS and Linux: open for writing
attributes the normal way and `set_modified`, which follows the link.
Alternative: the `filetime` crate gives link-itself on every OS, but adds
a dependency (and another `windows-sys` version) for behavior nobody needs
on Unix.

**Missing path.** The open fails with `NotFound`: return without error, so
a plugin can touch `settings.json` before Windows Terminal ever ran. Other
errors throw.

**Change tracking.** `touch` does not record anything: content does not
change, so the outcome stays `unchanged`. The existing `Tracker::touch`
(remembers content before a write) is renamed to `Tracker::record` so the
two names do not clash.

## Risks / Trade-offs

- An app that ignores time-only changes → the plugin's reload does nothing;
  the change applies on the next start. Only Windows Terminal relies on it
  now, and that case was tested by hand.
- Platform difference for symlinks → documented in `themectl.d.ts` and
  `docs/plugins.md`.
