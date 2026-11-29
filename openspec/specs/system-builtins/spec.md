# System Builtins Specification

## Purpose

Defines the two Rust builtins that change OS settings on macOS and Windows:
the system light or dark mode and the desktop wallpaper.

## Requirements

### Requirement: Builtins follow the plugin contract
`system-appearance` and `wallpaper` SHALL be targets with `platforms = ["macos", "windows"]`, listed, enabled and reported like plugins. On Linux they SHALL be inactive and silent. Their `reset` SHALL do nothing, so the desktop is never cleared.

#### Scenario: No wallpaper for a theme
- **WHEN** the new theme has no wallpaper candidates
- **THEN** the `wallpaper` builtin is skipped and the desktop keeps its picture

#### Scenario: Linux
- **WHEN** a theme is applied on Linux
- **THEN** neither builtin runs or prints anything

### Requirement: System appearance
`system-appearance` SHALL always be supported and SHALL set the OS to dark mode for `dark` themes and light mode for `light` themes. It SHALL read the current mode first and report unchanged when it already matches. On macOS it SHALL use `osascript`; on Windows it SHALL set `AppsUseLightTheme` and `SystemUsesLightTheme` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` and broadcast the change.

#### Scenario: macOS automation denied
- **WHEN** `osascript` fails because themectl may not control System Events
- **THEN** the builtin fails with the osascript message and other targets still run

#### Scenario: Already in the right mode
- **WHEN** the OS is in dark mode and a dark theme is applied
- **THEN** nothing is written or broadcast and the outcome is unchanged

#### Scenario: Windows light theme
- **WHEN** a light theme is applied on Windows
- **THEN** both registry values are 1 and open windows are told the setting changed

### Requirement: Desktop wallpaper
`wallpaper` SHALL be supported when `ctx.wallpaper` is set, and SHALL set that file as the desktop picture on every display. It SHALL read the current desktop picture first and report unchanged when it is already that file. On macOS it SHALL use `osascript`; on Windows `SystemParametersInfoW` with `SPI_SETDESKWALLPAPER`, saved to the user profile.

#### Scenario: Wallpaper chosen
- **WHEN** the core picked `/x/latte/wallpaper/a.png`
- **THEN** the desktop shows that file and the outcome names it

#### Scenario: Setting fails
- **WHEN** the OS call fails
- **THEN** the builtin fails with the OS error and other targets still run
