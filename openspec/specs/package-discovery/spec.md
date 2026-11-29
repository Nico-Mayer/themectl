# Package Discovery Specification

## Purpose

Defines how users find themes and plugins to install and see which plugins
they have.

## Requirements

### Requirement: Search
`themectl search [query]` SHALL list GitHub repositories with the topic `themectl-theme` or `themectl-plugin`, optionally filtered by `query`, sorted by stars, once per repository, showing kind, `owner/name`, description and the url to install. It SHALL send `GITHUB_TOKEN` when set and SHALL report a rate limit with a hint to set it.

#### Scenario: Results
- **WHEN** the user runs `themectl search nord`
- **THEN** each line shows whether it is a theme or a plugin and an `https://github.com/...` url

#### Scenario: No results
- **WHEN** nothing matches
- **THEN** it says so and exits 0

#### Scenario: Rate limited
- **WHEN** GitHub answers 403 or 429 with no requests remaining
- **THEN** the command fails and suggests setting `GITHUB_TOKEN`

### Requirement: Plugin list
`themectl plugin list` SHALL list the builtins and every plugin in the lockfile with name, version, source (url with short commit, or local path) and whether it is missing on this machine. `--json` SHALL print the same data.

#### Scenario: Local plugin
- **WHEN** a plugin was installed from `./my-plugin`
- **THEN** its source shows the path

#### Scenario: Missing clone
- **WHEN** a git entry has no clone on this machine
- **THEN** it is marked missing and the output suggests `themectl sync`
