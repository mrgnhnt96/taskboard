# Build the calmer goals list

Approved by Morgan on 2026-12-18. Design: https://claude.ai/artifact/KqDhrkyEVVwemHmQkFXaFL (version 1797620520-7df4).
The source is `screen.html` and `theme.css` beside this file; where this page and the source differ, the source wins.
App code today: `crates/taskboard-app/src/ui/sidebar.rs`. This changes only the goals list in the left panel. Its base
is the approved `design/left-panel`. The page on the right is placeholder. Goal names, questions and tasks are samples.

There is no `spec.json` for this flow: check against the source and the artifact.

## List
- Two groups: "Waiting on you" (asks, failed, held), then "In progress". Only the first heading is `warn-fg`; the other is `muted`.
- One line a goal: ref, name, one end figure. Row 32 px high, 8 px side padding and gaps, radius 6.
- Names waiting on Morgan and the open goal use `text`; the rest use `muted`. Refs take the row's colour, not purple.
- End figure: `10/15`, or `Stuck 3d` (`warn-fg`), `Failed` (`down`), `Held`, `After G15`.
- Gone from the row: progress bar, "? Asks you", project, age.
- Under a project filter, waiting goals and the open goal still show; a row from another project shows that project instead of the count.
- Names take two lines when the list is under 14rem wide (enlarged text).
- Hairline (`border-2`, 1 px, inset 8 px, 8 px below the last row) above "In progress", only when a group is above it. It scrolls away when the heading sticks.

## Card
- 300 px wide, 12 px padding, radius 6, `card` fill, `border-2` edge. 8 px right of the panel, level with the row, kept 8 px inside the window.
- Order: full name (13 px bold); status line; bar (4 px); counts; project pills and time.
- Status line: bold lead, then the question or task.
  - `Asks you` + the newest open question, worded as on Needs you, + `2 more` when there are others (`warn-fg`)
  - `Failed` + why (`down`); `Held` + why; `Stuck on` + task (`warn-fg`); `Starts after G15`
  - `Working on`, `In review` or `Next` + task
- Bar: done `up`, in review `results`, working `accent`, left `border-2`.
- Counts: `6 of 21 · 5 working`. Leave out a count when the status line already names that one task.
- Pills: one per project, at least 24 px high, fully round, `panel-2` fill, `border-2` edge. A click opens the project's page. A cut name shows in a tooltip.
- Time: `14m` alone in the bottom right corner, `muted`; a screen reader hears "Updated 14m ago". No time, no label.
- Pills wrap in their own column, 12 px from the time, so they never push or cover it.

## Behaviour
- Opens after 300 ms of hover or keyboard focus. With a card open, another row's card replaces it at once.
- Stays while the pointer is on the row or the card; closes 300 ms after it leaves both.
- Safe triangle: while the pointer heads for the open card, rows on the way don't replace it unless it rests on one for 150 ms. Test the diagonal path from a row to its pills.
- Esc closes it, also when it was opened by hover and nothing has focus.
- Keys: Right arrow goes from a row into its pills; Left and Right move between them; Home and End go to the ends; Left on the first, Esc and Tab go back to the row; Up and Down go to the previous or next goal.
- Right-click menu adds `Open project <name>` for each project, in its own group.
