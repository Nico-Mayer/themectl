# Network Access Specification

## Purpose

Defines how `themectl` connects to outside resources such as git remotes
and web APIs: time limits, parallel work on independent items, and what one
failed item means for the others.

## Requirements

### Requirement: Time limit on every network call
Every network call that themectl makes itself SHALL have a time limit. A `git` network call SHALL stop when no data arrives for 120 seconds. A search request SHALL stop after 20 seconds. A call that reaches its limit SHALL fail with a message that names the resource and the limit. Downloads requested by plugins follow the `plugin-api` capability.

#### Scenario: Remote never answers
- **WHEN** `themectl update` fetches an entry whose remote accepts the connection and then sends nothing
- **THEN** after about 120 seconds that entry is reported as failed with a message naming its url and the time limit

#### Scenario: Install from a dead remote
- **WHEN** `themectl install <url>` runs and the remote accepts the connection and then sends nothing
- **THEN** after about 120 seconds the command fails, nothing is installed and the temporary folder is removed

#### Scenario: Slow download that still moves
- **WHEN** a fetch takes five minutes and data keeps arriving during that time
- **THEN** it is not stopped and succeeds like a fast fetch

#### Scenario: Fetch after a stopped fetch
- **WHEN** a fetch into a clone was stopped by the time limit and `themectl update` runs again with a working remote
- **THEN** the fetch into the same clone succeeds without manual cleanup

### Requirement: Independent network steps run in parallel
A command that needs the network for several independent items SHALL run those network steps in parallel, with at most 8 running at the same time. A new step SHALL start as soon as a running step ends, without waiting for other running steps. `update` and `sync` SHALL do this for their git entries.

#### Scenario: Update of several entries
- **WHEN** `themectl update` handles five git entries and each fetch takes about one second
- **THEN** the fetches overlap and the command waits about as long as the slowest fetch, not the sum

#### Scenario: More entries than the limit
- **WHEN** `themectl sync` has 20 entries to fetch
- **THEN** no more than 8 fetches run at any moment and all 20 are handled

#### Scenario: Single entry
- **WHEN** `themectl update nord` handles one entry
- **THEN** it runs one network step at a time

#### Scenario: One slow step does not hold back a free slot
- **WHEN** `themectl update` handles 9 entries, the first one takes 10 seconds and the others take 1 second each
- **THEN** the ninth entry starts after about 1 second, not after the first one ends

### Requirement: One failed item does not stop the others
A network failure or time limit for one item SHALL NOT stop or change the handling of other items. Each item SHALL get its own result, and the command SHALL exit with a failure code when any item failed.

#### Scenario: One remote is down
- **WHEN** `themectl update` handles three entries and the remote of the second is unreachable
- **THEN** the first and third entries are updated, the second is reported as failed, and the exit code is not zero

#### Scenario: Sync leaves no partial folder
- **WHEN** `themectl sync` fetches a missing entry and the fetch fails or reaches the time limit
- **THEN** no folder for that entry is left in the data folder, on macOS, Linux and Windows

### Requirement: Prompts and local checks come before network work
A command with parallel network steps SHALL finish all local checks and all prompts for its items before the first step that downloads into or changes a clone starts. Steps that only ask a remote for its newest commit SHALL run before the prompts, so only items that change are asked. No prompt SHALL appear while network steps run.

#### Scenario: Two clones with local changes
- **WHEN** `themectl update` runs in a terminal and two clones with new commits have local changes
- **THEN** both discard prompts are asked, in lock file order, after all remotes were asked for their newest commit and before any fetch starts

#### Scenario: Skipped entry
- **WHEN** the user answers no for one clone
- **THEN** that entry is skipped without a fetch and the others are fetched

### Requirement: Stable results from parallel work
The results of parallel network steps SHALL be reported in lock file order, whatever order the steps finish in. Changes to `themectl.lock` SHALL be written one entry at a time, never by two steps at once.

#### Scenario: Later entry finishes first
- **WHEN** the fetch of the last entry finishes before the fetch of the first
- **THEN** the result lines still appear in lock file order

#### Scenario: Lock file after a parallel update
- **WHEN** `themectl update` moves four entries to new commits
- **THEN** `themectl.lock` pins all four new commits and every other entry is unchanged

### Requirement: Future network work follows the same standard
A new or changed command that connects to an outside resource SHALL be checked against this capability.

#### Scenario: New command with a network step
- **WHEN** a future change adds a network call or a command that handles several remote items
- **THEN** its acceptance checks cover the applicable requirements from this capability
