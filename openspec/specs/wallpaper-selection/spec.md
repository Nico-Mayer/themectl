# Wallpaper Selection Specification

## Purpose

Defines which image files are wallpaper candidates for a theme and how the
core picks one, so light themes get light wallpapers and dark themes dark
ones.

## Requirements

### Requirement: Candidate folders
The candidates for a variant SHALL come from the variant's `wallpaper/` folder, the family's `wallpaper/` folder, and each entry of `wallpaper_sources`: an entry with a slash is a theme id (`family/variant`) and maps to that variant's `wallpaper/` folder; a plain name maps to `shared_wallpapers/<name>/` in the config root. Missing folders SHALL be ignored.

#### Scenario: Shared collection
- **WHEN** `wallpaper_sources = ["nature"]` and `shared_wallpapers/nature/` exists
- **THEN** its images are candidates

#### Scenario: Other theme's wallpapers
- **WHEN** `wallpaper_sources = ["nord/polar"]`
- **THEN** the images in `nord/polar/wallpaper/` are candidates

#### Scenario: Missing source
- **WHEN** a source names a folder that does not exist
- **THEN** it adds no candidates and causes no error

### Requirement: Appearance subfolders
The variant's own folder SHALL be used whole. In every other folder, top-level images SHALL fit every variant, and images in `light/` or `dark/` SHALL only fit variants with that `appearance`.

#### Scenario: Light variant
- **WHEN** `latte` (light) is applied and the family folder has `light/a.png`, `dark/b.png` and `c.png`
- **THEN** the candidates include `a.png` and `c.png` but not `b.png`

### Requirement: Image files
Candidates SHALL be files ending in `.jpg`, `.jpeg` or `.png`, and on macOS also `.heic`, case-insensitive. Other files and deeper folders SHALL be ignored.

#### Scenario: Other file
- **WHEN** a folder holds `README.md`
- **THEN** it is not a candidate

### Requirement: Random pick
The core SHALL pick one candidate at random, avoiding the current wallpaper when another candidate exists. With no candidates, `ctx.wallpaper` SHALL be null.

#### Scenario: Avoid repeat
- **WHEN** there are two candidates and one is the current wallpaper
- **THEN** the other is picked

#### Scenario: No candidates
- **WHEN** a theme has no wallpaper folders
- **THEN** `ctx.wallpaper` is null and the `wallpaper` builtin is skipped as unsupported
