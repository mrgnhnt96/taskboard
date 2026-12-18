## Verdict

All three requests are met visually: project names are pills without commas, the time reads "14m" in the card's bottom right corner, and wrapped pills never push it out of place. One problem should be fixed before this round is accepted. Moving the pointer diagonally from a goal to its pills often swaps the card to a different goal, so the pills are hard to reach and the click can open the wrong project (R1).

I reviewed the macOS canvas build with real pointer and key input. I opened the card at all six presets plus 900×560 and 1366×600, across both screens and the default, mixed and problem states. Each size was checked in one scheme, so light and dark were both covered, but not at every size. Measurements found no contrast failures and no pill under 24px. The only failures at real data were cut pill labels at 200% text.

First impression: blurred, the list and page stay organised, the card reads as one quiet object, and the pills don't compete with its title or status.

Counts: 0 catastrophes, 1 major, 3 minor, 1 cosmetic. R4 is last round's R3, still open.

## Findings

### R1 · 3 Major · Moving diagonally to the pills swaps the card to another goal
- **Element:** Both screens › Active goals › goal hover card › project pills. Reproduced on the Goal screen at 1440×900, dark, default state (G66, G68), and again with G66 on the Needs you screen at the same size.
- **Evidence:** Confirmed
- **Problem:** Caused by this round: the swap behaviour is older, but it only blocks a task now that the card holds buttons. The pills sit about 115px below the middle of the row, so the natural path to them crosses the rows underneath, and each of those rows replaces the card at once. Going from G66 to its first pill ended on G60's card. Going from G68 to "quill-tests" ended on G65's card. The person then clicks nothing, or clicks a different goal's project. It only works reliably by moving sideways into the card first, or from the last row of a group, such as G47.
- **Principle:** Hover content must be reachable without it vanishing [WCAG-1.4.13]; error prevention [NNG-H5]; targets must be easy to reach [NNG-FITTS]
- **Fix:** Add a safe triangle, as macOS submenus do. While the pointer is moving towards the open card, inside the triangle between its last position and the card's two left corners, ignore the rows it crosses. Swap when it leaves the triangle or rests on another row for about 150 ms. Keep the instant swap for straight up and down movement through the list.

### R2 · 2 Minor · Pill labels are cut at 200% text
- **Element:** Goal › Active goals › hover card for G338 › all six pills, at 900×560, light, 200% text, mixed state
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The pill is fixed at 24px high with a line height of 1, and it hides overflow. At 200% the label is 24px inside about 22px of space, so every pill loses about 4px and letters such as the "p" in "purah" lose their tails. The time beside them is not cut.
- **Principle:** Text stays whole at 200% [WCAG-1.4.4]
- **Fix:** Replace height: 24px with min-height: 24px, and set line-height: 1.125rem with padding: 2px 8px. Make the radius 999px so taller pills stay round. Set the time's line height to match, as max(24px, 1.125rem + 6px), so it stays level with the last row of pills.

### R3 · 2 Minor · Nothing tells keyboard users that Right Arrow reaches the pills
- **Element:** Both screens › Active goals › goal row and its hover card. Keys tested on G66 at 1366×768, light.
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The pills are outside the Tab order and are entered only with Right Arrow from the row. The card shows no hint, and the row has no aria-keyshortcuts, aria-controls or aria-describedby, so a screen reader isn't told either. The row's right-click menu offers "Show only <project>" but no "Open project", so there is no more discoverable route on this panel. Home, End, Up and Down also do nothing once a pill has focus.
- **Principle:** Recognition rather than recall [NNG-H6]; every command is reachable from a menu, with its shortcut shown [HIG-MACOS] [MS-KBD]
- **Fix:** Add "Open project <name>" for each project to the row's context menu, which Shift+F10 already opens. Add aria-keyshortcuts="ArrowRight" to the row. Inside the pills, make Home and End go to the first and last, and make Up and Down close the card and move to the previous or next goal.

### R4 · 2 Minor · Goal names are still cut at the default panel width
- **Element:** Both screens › Active goals › row names, at 900×560 (280px panel) and 1440×900 (320px panel)
- **Evidence:** Confirmed
- **Problem:** Already there; this is R3 from the last round and this round doesn't touch it. In the default state at 1440×900, 8 of 12 names end in an ellipsis. At 900×560 all nine rows in view do. The card shows the full name one goal at a time, which doesn't help when scanning the list.
- **Principle:** Recognition rather than recall [NNG-H6]
- **Fix:** Use 320px as the default panel width below 1280px too, and let names wrap to two lines where they still don't fit. If the owner prefers single-line rows, record that decision and close this finding.

### R5 · 1 Cosmetic · A shortened project name has no way to show its full text
- **Element:** Hover card › project pill with a very long name, at 900×560, dark. Tested by adding a 53-character name to G66's card; no project in the sample data is that long.
- **Evidence:** Confirmed
- **Problem:** Caused by this round. A name wider than the pill column ends in an ellipsis, and the pill has no tooltip. Two projects with the same long beginning would look identical. The layout itself holds: the time stayed in its corner with 17 pills and the long name.
- **Principle:** Recognition rather than recall [NNG-H6]
- **Fix:** When a pill is cut, show the full project name in a native tooltip on hover and on keyboard focus. No change is needed for names that fit.

## What works

- The time holds its corner. With six real pills on two rows, and with 17 test pills on seven rows, it stayed at the bottom right, level with the last row, and the card stayed inside the 900×560 window.
- The pills look pressable without shouting: a quiet fill, a clearer border on hover and a visible focus ring. They are 24px high, and their labels measured 8.87:1 in dark.
- Once focus is in the pills, the keys behave well. Left, Esc, Tab and Shift+Tab all leave cleanly, Space and Enter both open the project, and focus returns to the goal's row.
- A goal with no update time (G20) is coded to leave the time out rather than show an empty label.

## Not checked

- Screen reader output. The time's spoken label, "Updated 14m ago", sits on a plain span, where screen readers may ignore it. The row's own name already includes the age.
- The native Rust app. Only the HTML canvas was driven, so pointer timing and keyboard focus need checking there.
- The project page a pill opens. The canvas only shows a message, "Opens the quill-tests project".
- Both schemes at every size. Each size was measured in one scheme, and 200% text only at 900×560 in light.
- The "All clear" state, which has no goals and so no card.
- The composition audit at the largest and smallest sizes. It ran once, on G64's card at 1440×900, dark.
- The card with a project filter on, and with the panel dragged to other widths (240 to 420px).
- Touch input, real display scaling and motion.
- The right-hand page column, which the brief says is placeholder. I noticed no separate problems outside the scope.
- One reviewer finds only some of the problems. A second reviewer, or watching the owner click a few pills, would find more.
