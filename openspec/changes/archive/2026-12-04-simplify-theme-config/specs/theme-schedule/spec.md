## MODIFIED Requirements

### Requirement: Schedule settings
`themectl.toml` MAY hold `[schedule]` with two required slots, `light` and `dark`, each `{ at = "HH:MM", theme }`. `at` SHALL be a 24-hour local time and the two slots SHALL differ. `theme` SHALL be a theme id (`name` or `name:variant`), the word `random`, or a non-empty list of theme ids. An invalid `[schedule]` SHALL stop every command with a message naming the file and the key.

#### Scenario: Valid schedule
- **WHEN** `[schedule]` sets `light = { at = "07:00", theme = "random" }` and `dark = { at = "19:00", theme = ["nord:night", "everforest"] }`
- **THEN** themectl accepts it

#### Scenario: Old id form
- **WHEN** `[schedule.dark]` sets `theme = "nord/night"`
- **THEN** themectl stops and the message names `schedule.dark.theme` and the `name` or `name:variant` form

#### Scenario: Bad time
- **WHEN** `[schedule.light]` sets `at = "7am"`
- **THEN** themectl stops and the message names `schedule.light.at` and the `HH:MM` format

#### Scenario: Missing slot
- **WHEN** `[schedule]` has `light` but no `dark`
- **THEN** themectl stops and the message names the missing `dark` slot

#### Scenario: Same time
- **WHEN** both slots use `at = "07:00"`
- **THEN** themectl stops and says the slots need different times

### Requirement: Auto applies once per slot
`themectl auto` SHALL apply the active slot's theme only when `state.toml` records no slot start or one earlier than the active slot's start; otherwise it SHALL change nothing. After applying, it SHALL record the active slot's start even when a plugin failed, so a failing plugin does not cause a new pick every run.

#### Scenario: Manual set is kept
- **WHEN** auto applied the dark slot at 19:00 and the user then runs `themectl set nord:day`
- **THEN** later `auto` runs before 07:00 change nothing and `nord:day` stays

#### Scenario: Missed slot
- **WHEN** the machine slept from 18:00 to 21:00 and `auto` runs at 21:03
- **THEN** the dark slot's theme is applied

#### Scenario: Nothing to do
- **WHEN** the active slot's start is already recorded
- **THEN** `auto` applies nothing and exits 0

### Requirement: Slot theme choice
For a theme id, `auto` SHALL apply that theme. For `random`, it SHALL pick like `set random` with the slot's appearance. For a list, it SHALL pick uniformly among the resolvable listed themes other than the current one, or the current one when it is the only one. Like `set`, it SHALL pick a new wallpaper for the theme.

#### Scenario: Random dark
- **WHEN** the dark slot starts with `theme = "random"`
- **THEN** a dark theme other than the current one is applied

#### Scenario: List with a missing theme
- **WHEN** the list holds `nord:night` and `gone:x`, and `gone:x` does not resolve
- **THEN** `nord:night` is applied and the log warns about `gone:x`

#### Scenario: Nothing resolves
- **WHEN** no listed theme resolves
- **THEN** `auto` applies nothing, does not record the slot, logs the error and exits 1
