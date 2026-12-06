## MODIFIED Requirements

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

### Requirement: Prompts and local checks come before network work
A command with parallel network steps SHALL finish all local checks and all prompts for its items before the first step that downloads into or changes a clone starts. Steps that only ask a remote for its newest commit SHALL run before the prompts, so only items that change are asked. No prompt SHALL appear while network steps run.

#### Scenario: Two clones with local changes
- **WHEN** `themectl update` runs in a terminal and two clones with new commits have local changes
- **THEN** both discard prompts are asked, in lock file order, after all remotes were asked for their newest commit and before any fetch starts

#### Scenario: Skipped entry
- **WHEN** the user answers no for one clone
- **THEN** that entry is skipped without a fetch and the others are fetched
