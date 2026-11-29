# Spec Delta

## MODIFIED Requirements

### Requirement: Assets
`asset(src, options)` SHALL return a local file path. A relative `src` SHALL resolve inside the plugin directory, or with `{ from: "theme" }` inside the variant folder first and then the family folder; one that escapes SHALL throw. An `https://` URL SHALL be downloaded once into the cache and reused, within the hook deadline. Other URL schemes SHALL throw.

#### Scenario: Relative path escapes
- **WHEN** a plugin calls `asset("../other/x.png")`
- **THEN** it throws and names the path

#### Scenario: Cached download
- **WHEN** `asset` is called twice with the same URL
- **THEN** the second call makes no network request and returns the same path

#### Scenario: Download fails
- **WHEN** the URL returns HTTP 404
- **THEN** `asset` throws with the URL and status, and nothing is cached

#### Scenario: Theme file from the variant folder
- **WHEN** a plugin calls `asset("nvim.lua", { from: "theme" })` and both `catppuccin/latte/nvim.lua` and `catppuccin/nvim.lua` exist
- **THEN** it returns the variant's file

#### Scenario: Theme file from the family folder
- **WHEN** only `catppuccin/nvim.lua` exists
- **THEN** it returns the family's file

#### Scenario: Theme file missing
- **WHEN** neither folder has the file
- **THEN** it throws and names the file and the theme id
