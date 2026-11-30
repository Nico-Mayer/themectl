# Package Discovery Specification

## Purpose

Defines how users find themes and plugins to install and see which plugins
they have.

## Requirements

### Requirement: Search
`themectl search [query]` SHALL list GitHub repositories with the topic `themectl-theme` or `themectl-plugin`, optionally filtered by `query`, sorted by stars, once per repository, showing kind, `owner/name`, description and the url to install. It SHALL send `GITHUB_TOKEN` when set and SHALL report a rate limit with a hint to set it. `--json` SHALL print an array of `{ kinds, repo, description, url, stars }` in the same order.

#### Scenario: Results
- **WHEN** the user runs `themectl search nord`
- **THEN** each line shows whether it is a theme or a plugin and an `https://github.com/...` url

#### Scenario: No results
- **WHEN** nothing matches
- **THEN** it says so and exits 0

#### Scenario: Rate limited
- **WHEN** GitHub answers 403 or 429 with no requests remaining
- **THEN** the command fails and suggests setting `GITHUB_TOKEN`

#### Scenario: JSON
- **WHEN** a repository has both topics and the user runs `themectl search --json`
- **THEN** it appears once with `kinds` as `["theme", "plugin"]`, and `description` is null when the repository has none

#### Scenario: JSON without results
- **WHEN** nothing matches and the user runs `themectl search nope --json`
- **THEN** stdout is `[]` and the exit code is 0

### Requirement: Plugin list
`themectl plugin list` (alias `ls`) SHALL list the builtins and every plugin in the lockfile with name, version, source (url with short commit, or local path) and whether it is missing on this machine. `--json` SHALL print the same data.

#### Scenario: Local plugin
- **WHEN** a plugin was installed from `./my-plugin`
- **THEN** its source shows the path

#### Scenario: Missing clone
- **WHEN** a git entry has no clone on this machine
- **THEN** it is marked missing and the output suggests `themectl sync`

#### Scenario: Alias
- **WHEN** the user runs `themectl plugin ls`
- **THEN** it behaves exactly like `themectl plugin list`
