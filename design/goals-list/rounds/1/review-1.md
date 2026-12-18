## Verdict

This macOS app's goals list is now clearly calmer, and the round answers the owner's complaint. I reviewed the local canvas build with real mouse, wheel and key input. I measured all six presets plus 900×560 and 1366×600, in four data states. Both colour schemes were measured at 900×560; the other sizes were each measured in one scheme. 200% text was measured at 900×560.

First impression: in the blurred 1440×900 screen, the Needs you badge and the white "Waiting on you" names come first, and "In progress" recedes. The list reads as organised, not cluttered. There are no text contrast failures.

Counts: 0 catastrophes, 1 major, 4 minor, 1 cosmetic. The top problem is R1: when the open goal isn't in the list, Tab skips the whole list. Most of the rest comes from moving project, status and age off the rows and into a hover card. That card covers the next rows, gets clipped at 200% text, and leaves the project filter unexplained.

## Findings

### R1 · 3 Major · Tab skips the whole goals list when the open goal isn't in it
- **Element:** Goal › Active goals › rows, state "Failed, held, waiting", at 1440×900 and 900×560, both schemes
- **Evidence:** Confirmed
- **Problem:** Already there in the logic; exposed by this round, because the new mixed data has no G66. With G66 open and absent from the list, every row has tabindex -1. Three Tabs from Search go Needs you, project filter, then the Projects icon, so a keyboard user can't reach any goal. The same would happen in the app for any open goal that isn't active, such as a finished one.
- **Principle:** Every function works from the keyboard, and a group always keeps one tab stop [WCAG-2.1.1] [MS-KBD]
- **Fix:** Set tabindex 0 on the open goal's row only if that row is rendered; otherwise set it on the first row. In goalRow, replace the `openRef ? g.ref === openRef : i === 0` test with one that checks whether openRef is in the rendered goals.

### R2 · 2 Minor · The project filter no longer explains what it shows
- **Element:** Goal › Active goals › project filter set to helm-charts, 1440×900, dark
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The filter deliberately keeps all waiting goals and the open goal, but the rows no longer name their project. With "helm-charts" chosen, the menu says 1 goal and the toast says "Showing helm-charts's goals", yet seven goals show and only G47 belongs to it. The open G66 sits under "In progress", so the "Nothing in progress in helm-charts" line never appears. The filter looks broken.
- **Principle:** Visibility of system status [NNG-H1]; recognition rather than recall [NNG-H6]
- **Fix:** While a filter is on, apply it to both groups and end the waiting group with one quiet row, such as "5 more waiting in other projects", that clears the filter. If waiting goals must all stay listed, show the project in muted 12px text on the rows that don't match, only while filtered. Keep the open goal, but still show "Nothing in progress in helm-charts".

### R3 · 2 Minor · The detail card covers the next rows on every hover and arrow key
- **Element:** Both screens › Active goals › row detail card, 1440×900 and 900×560
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The card used to appear only for cut-off names; now every row has one. It opens directly below the row and hides the next one to two rows. With the arrow keys it opens at once, so it covers the row you are about to move to. Scanning down the list brings back the busyness this round removed.
- **Principle:** Every element earns its place [NNG-H8] [SCR-5]; extra content on hover or focus shouldn't get in the way [WCAG-1.4.13]
- **Fix:** Open the card to the right of the panel, 8px past its edge and top-aligned with the row, so no row is covered. Use the 500 ms delay for keyboard focus too, restarted on each arrow press.

### R4 · 2 Minor · The detail card runs off the bottom of the window at 200% text
- **Element:** Goal › Active goals › G40 detail card, 900×560, 200% text, dark
- **Evidence:** Confirmed
- **Problem:** Caused by this round: the taller card and its details are new, while the missing bottom limit was already there. On the last row the card spans 774 to 958px but the window ends at 865px, so about half of it is cut off. The card is now the only place in the list that shows project, review status and age.
- **Principle:** No loss of content at 200% text [WCAG-1.4.4]
- **Fix:** Limit the card's top to window height minus card height minus 8px. If it stays below the row, flip it above when it doesn't fit. The side placement in R3 needs the same limit.

### R5 · 2 Minor · Goal names are cut short in narrow windows
- **Element:** Both screens › Active goals › row names at 900×560 and 960×1080 (280px panel), and at 200% text
- **Evidence:** Confirmed
- **Problem:** Already there as single-line names. In the 280px panel all 12 names on the owner's board are cut, by 13 to 128px, for example "ARC tablet: Vova's iPad Pr…". At 200% text only about 10 to 15 characters remain ("ARC tablet…"), so G53 and G64 start the same and are told apart only by ref or hover.
- **Principle:** Recognition rather than recall [NNG-H6]; text stays usable at 200% [WCAG-1.4.4]
- **Fix:** Let names wrap to two lines when text is enlarged (from about 150%). At normal size, widen the default panel from 280 to 300px below 1280px, which leaves the page 600px at the 900px minimum. Keep one line per row at normal size, since that is what makes the list calm.

### R6 · 1 Cosmetic · The detail card repeats the row and itself
- **Element:** Both screens › Active goals › detail card, such as G64 and G67
- **Evidence:** Confirmed
- **Problem:** Caused by this round. G64's card reads "roon · 1 of 5 · Stuck 3d · updated 3d ago", which gives the same three days twice. G67's card repeats the count already on its row and says "Asks you" under a "Waiting on you" heading. Meanwhile useful data is dropped: G63 has 5 tasks working, but its card shows only "Asks you".
- **Principle:** One fact, one place [SEC-7]; drop what the reader can infer (LESSONS L9)
- **Fix:** Show only what the row can't: project, then working and in-review counts, then age. For example "roon · 5 working · updated 7m ago" for G63 and "roon · 1 of 5 · no update for 3d" for G64, whose row shows Stuck in place of the count.

## What works

- The hierarchy now answers the request: white names for goals waiting on the owner, muted names for the rest, one warm heading, and a 12px extra gap between the two groups.
- One line per row with a single figure at the end. Status words appear only for exceptions (Failed, Held, Stuck, After G15), and always as words, not colour alone.
- All 12 goals fit without scrolling at 1440×900, and no text contrast failures were measured in light or dark.
- Arrow keys, Home, End, Shift+F10, right-click and Esc all work on the rows, and focus returns to the row when the menu closes.

## Not checked

- Screen reader output, and the native Rust app itself: only the HTML canvas was driven.
- 200% text at sizes other than 900×560, and both schemes at every preset.
- Dragging the panel divider, the 240px and 420px panel widths, the expanded page-names list, and the status and usage popovers, which this round did not change.
- A very long list (about 30 goals or more) and a single-goal list: no fixture exists for either.
- Loading and offline states for the goals list: the design has none to inspect.
- Touch input, real display scaling and motion.
- The right-hand page column, which the brief says is placeholder. Its "Needs you 8" heading sits above two sample rows, so it was not rated.
- The search field was flagged by the edge check, but that measured the bare input inside its bordered box, so it is not reported as a finding.
- One reviewer finds only some of the problems; a second reviewer or a short usability test with the owner would find more.
