# Wallpaper Selection Specification

## Purpose

Defines which image files are wallpaper candidates for a theme and how the
core picks one, so light themes get light wallpapers and dark themes dark
ones.

## Requirements

### Requirement: Candidate folders
The candidates for a theme SHALL come only from the theme's own folders: for a variant, the variant's `wallpaper/` folder and the theme's `wallpaper/` folder; for a theme without variants, the theme's `wallpaper/` folder. Missing folders SHALL be ignored. A theme SHALL NOT use wallpapers from other themes or from the config root.

#### Scenario: Variant and theme folder
- **WHEN** `catppuccin/latte/wallpaper/a.png` and `catppuccin/wallpaper/b.png` exist and `catppuccin:latte` is applied
- **THEN** both are candidates

#### Scenario: Theme without variants
- **WHEN** `everforest/wallpaper/a.png` exists and `everforest` is applied
- **THEN** it is a candidate

#### Scenario: Missing source
- **WHEN** a theme has no `wallpaper/` folder
- **THEN** it adds no candidates and causes no error

#### Scenario: Shared collection
- **WHEN** a theme still sets `wallpaper_sources = ["nature"]` and `shared_wallpapers/nature/` exists
- **THEN** its images are not candidates and the theme warns that `wallpaper_sources` is not a known setting

#### Scenario: Other theme's wallpapers
- **WHEN** a theme still sets `wallpaper_sources = ["nord:polar"]`
- **THEN** the images of `nord:polar` are not candidates

### Requirement: Appearance subfolders
The variant's own folder SHALL be used whole. In the theme's `wallpaper/` folder, top-level images SHALL fit every theme, and images in `light/` or `dark/` SHALL only fit themes with that `appearance`.

#### Scenario: Light variant
- **WHEN** `catppuccin:latte` (light) is applied and the theme's `wallpaper/` folder has `light/a.png`, `dark/b.png` and `c.png`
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
