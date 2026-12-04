## MODIFIED Requirements

### Requirement: Consistent product voice
Human-readable product text SHALL use a clear, direct, concise, and calm voice, with consistent terminology and sentence case for equivalent interface elements. A theme folder SHALL be called a theme and an entry of `[variants]` a variant; the word "family" SHALL NOT be used.

#### Scenario: Equivalent concepts appear across commands
- **WHEN** multiple commands refer to the same theme, variant, appearance, plugin, or action
- **THEN** they use the same user-facing term and capitalization for that concept

#### Scenario: Theme folder in messages
- **WHEN** a message, help text or doc refers to a theme folder such as `catppuccin`
- **THEN** it calls it a theme, not a family

#### Scenario: User scans command help
- **WHEN** `themectl` renders command, argument, or flag help
- **THEN** each description states its purpose in plain language without spelling errors, redundant wording, or unexplained internal terminology

### Requirement: Clear interactive decisions
Interactive prompts SHALL state the decision being requested and SHALL disclose material consequences before a destructive or overwrite action is confirmed.

#### Scenario: Local changes may be overwritten
- **WHEN** an update would replace a theme containing local changes
- **THEN** the confirmation names that theme and clearly states that continuing may discard its local changes

#### Scenario: User selects an item
- **WHEN** an omitted argument causes `themectl` to open a selector
- **THEN** the selector title identifies the kind of item being selected

### Requirement: Understandable operation feedback
Progress, success, skip, warning, and status text SHALL name the relevant action or state and SHALL include the affected object when needed to distinguish results.

#### Scenario: Operation completes successfully
- **WHEN** a user-triggered mutation completes
- **THEN** human-readable feedback confirms the completed action and identifies the affected theme, file, or resource when useful

#### Scenario: Operation is skipped
- **WHEN** `themectl` intentionally skips work
- **THEN** human-readable feedback states what was skipped and why

#### Scenario: Status uses visual symbols
- **WHEN** status output uses color or symbols to distinguish states
- **THEN** adjacent text also communicates each state without requiring color or symbol interpretation
