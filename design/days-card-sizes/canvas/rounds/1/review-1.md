## Verdict

Reviewed as a native macOS app (pointer and keyboard), through the HTML canvas build plus its source code (src/3-data.js, 4-grid.js, 5-cards.js, 6-app.js, 2-grid.css). I used every screen with real input from the driver. Sizes covered: macbook 1440×900 (main pass), snap-half 960×1080, mac-half 720×900 (6 columns), desktop-qhd 2560×1440 and the 720×480 minimum window, in light and dark, at 200% text, and in the default and loading states. First impression: the default Days and Many widgets layouts look calm and tight. Blurred, they read as even rows of cards, every column ends on the same row, and nothing outside the content stands out. The round fixes the starting layout but not arranging. As soon as Morgan moves or resizes a card, the grid only lets cards fall straight up. Nothing slides sideways to fill a gap, so every edit leaves holes and uneven column ends. The design's own "Resizing a card" and "At a size limit" scenes show the same thing: a 4-column × 6-row hole beside the resized card, and an empty band under Agent estimates. That defeats the owner's main ask ("Everything should be tight and laid out nicely"). Counts: 0 Catastrophe, 3 Major, 7 Minor, 4 Cosmetic. Top problem: R1, arranging by hand brings back the gaps and ragged columns this round was meant to remove.

## Findings

### R1 · 3 Major · Moving or resizing a card leaves holes and ragged columns (caused by this round)
- **Element:** Days › card grid › Arrange: pointer move, corner resize, keyboard move and resize, and Size menu presets, at macbook 1440×900 with 12 columns, light
- **Evidence:** Confirmed
- **Problem:** In every edit I tried, the layout stopped being tight. (1) Dragging 'Waiting on you' 500px left dropped it at column 4. That left a 3-column × 4-row hole at columns 1–3 and a 1-column hole at column 8, and pushed Agent time down. (2) Resizing a card to 3×8 with the corner left column 12 empty for 8 rows. (3) Moving and resizing by keyboard left a 5-column × 6-row hole beside Hours saved and pushed 'How long tasks took' down to row 18. (4) The design's own 'Resizing a card' scene shows an empty 4-column × 6-row area left of the 8×6 card, and 'At a size limit' shows an empty band under Agent estimates. compact() sorts cards by row and only moves each one straight up in its own columns. It never shifts a card sideways or widens a neighbour, so a gap opens whenever a card moves away. The tight result happens only in the default layout, through land() and settle(), and the very first edit undoes it.
- **Principle:** Visual order and grouping by space: the screen should keep its sections aligned with no unplanned gaps [SCR-4] [SEC-2]. The system's feedback should match the user's goal, here 'tight and laid out nicely' [NNG-H1] [NNG-H8].
- **Fix:** Run one packing pass after every move, resize or preset change, on the live preview while dragging and again when the card drops. The pass should treat the card being placed as pinned. Its steps: (a) compact upward as now; (b) slide each card left into any gap that is at least as wide as the card; (c) widen a card into a gap of 1–2 columns beside it, as land() already does, but only for cards Morgan hasn't sized; (d) extend the shortest card in each run of columns down to the row where the neighbouring columns end, within its max height. Keep any size Morgan set: steps (c) and (d) change only cards whose size is 'auto'. Show the would-be layout as a dashed ghost while dragging so the reflow is visible before release.

### R2 · 3 Major · The 6-column narrow layout has staggered holes and uneven column ends (caused by this round)
- **Element:** Narrow window screen › card grid at mac-half 720×900 (632px grid, 6 columns), default state; also 720×480
- **Evidence:** Confirmed
- **Problem:** At 6 columns the bottom of the grid is no longer tight. Column 6 is empty beside 'Reviews: PRs reviewed', there is a gap left of 'Done today', and the left columns end at row 37 while the right ones end at row 39. Fill is 95.7%. narrow() halves each card's width and compacts, but never calls settle(), so the stretch-to-fill that makes the wide layout tight is skipped. Lens also becomes a 3×7 card that is mostly blurred placeholder.
- **Principle:** As the screen narrows, sections collapse in a planned order and the layout stays orderly [SCR-6] [SCR-4]. Every feature is reachable and laid out at every width class [tablet:AND-WSC].
- **Fix:** Call settle() at the end of narrow() for auto-sized cards, and run the same hole-filling pass as R1. Map widths 12→6 by rounding to {3, 6} (a third becomes half, a half or more becomes full) instead of halving, so pairs of cards line up. Give Lens a minimum of 6 columns at the 6-column layout (full width, 4 rows) so it isn't a tall, narrow blur.

### R3 · 3 Major · Esc throws away the whole arrangement, and Esc during a drag doesn't cancel it (caused by this round)
- **Element:** Arrange › keyboard Esc with no card lifted, and Esc while dragging a card with the pointer, at macbook 1440×900
- **Evidence:** Confirmed
- **Problem:** Pressing Esc in Arrange with no card lifted calls endArrange(false). It discards every move and resize made in the session with no question and no Undo toast, after Morgan may have spent minutes arranging. Esc is also the key you press to back out of one lifted card, so pressing it once too often is easy. The reverse also happens: pressing Esc in the middle of a pointer drag doesn't put the card back. I pressed Esc before releasing, and the card was still dropped at the new spot (notes moved to 0,4).
- **Principle:** User control and freedom: Esc cancels the transient action, not a whole session of work. Destructive actions can be undone [NNG-H3] [NNG-H5]. Drags can be cancelled with Esc [MS-KBD] [WCAG-2.5.7].
- **Fix:** While a pointer drag is in progress, Esc ends the drag and returns the card to where it started (keep the start position, listen for keydown during the drag, and ignore the pointerup that follows). With no card lifted, Esc should do nothing, or move focus to the Arrange bar. If it must cancel and there are changes, show the same Undo toast used for presets: 'Arrangement discarded · Undo ⌘Z', for 10 s. Leave the explicit Cancel button as the only way to discard without a prompt.

### R4 · 2 Minor · Dimmed card content in Arrange fails text contrast (caused by this round)
- **Element:** Arrange › every card body (.grid.arr .c-b, opacity .72), light and dark, at every size
- **Evidence:** Confirmed
- **Problem:** Arrange fades card content to 72% opacity so the frames stand out. Body text then measures #8c8882 on #fff = 3.52:1 in light mode (46 texts) and #827d74 on #221f1d = 4.03:1 in dark mode (37 texts). Morgan still has to read the content to decide where each card goes.
- **Principle:** Text contrast at least 4.5:1 [WCAG-1.4.3].
- **Fix:** Remove the opacity on .c-b, or raise it to 0.9 and set secondary text to at least #6f6b66 in light mode (4.9:1 on #fff) and #a39d94 in dark mode (6.2:1 on #221f1d). Show Arrange mode with the card frames instead: the grid guide, dashed handles and the corner grip already do that.

### R5 · 2 Minor · 'Show all N' appears when every row would fit without the button (caused by this round)
- **Element:** Many widgets › 'Deploys' (3 of 5 bars, 'Show all 5') and 'Comments by category' (5 of 7), at macbook 1440×900, default
- **Evidence:** Confirmed
- **Problem:** fitAll() shows the 'Show all' button first and then counts how many rows fit in the space left. When the button's own height is the only reason the last rows don't fit, the card hides rows and shows the button. I measured 59px free with about 54px needed for the 2 hidden rows. Morgan has to click to see data that would have fit, and the card looks cut short.
- **Principle:** Aesthetic and minimalist design. Don't hide content that fits [NNG-H8] [NNG-H6].
- **Fix:** In fitAll(), first measure with the button hidden. If every row fits, keep the button hidden. Only if some row doesn't fit, show the button and count again.

### R6 · 2 Minor · The Number card's Wide preset disagrees with the reference page and hides the list (caused by this round)
- **Element:** Size menu › Number › Wide, versus Card sizes reference › Number › 'Wide · 8 × 5'; 'At a size limit' scene, at macbook
- **Evidence:** Confirmed
- **Problem:** TYPES.number.presets.Wide is 8×3, but the Card sizes page shows Number Wide as 8×5 with a PR list. Choosing Wide on 'Reviews: today's PRs' gives 8×3. The list needs 4 or more rows, so it disappears and leaves a wide card with one number and a lot of empty space. The 'At a size limit' scene shows the same empty 8×3 card. Morgan picks a preset based on the reference and gets something else.
- **Principle:** One fact, one place, and the same name meaning the same thing everywhere [SEC-7] [NNG-H4].
- **Fix:** Make one table the single source for both the menu and the reference page. Either change Wide to 8×4, the smallest height where the list shows, and show that on the reference, or keep 8×3 and show the reference card at 8×3 without the list. Prefer 8×4 so the preset is useful.

### R7 · 2 Minor · Keyboard resize hints are hidden, and the tooltip promises something that doesn't work (caused by this round)
- **Element:** Arrange › card corner grip tooltip 'Drag to resize · ⇧ + arrow keys', and the bar's visually hidden #arr-keys, at macbook
- **Evidence:** Confirmed
- **Problem:** Shift+arrow on a focused card does nothing, with no message, unless the card was lifted with Space first. The grip tooltip says '⇧ + arrow keys' without mentioning Space, and the only explanation of Space, arrows and Shift+arrows is in a visually hidden element that sighted keyboard users never see. Morgan presses Shift+arrows, nothing happens, and he concludes keyboard resize is broken.
- **Principle:** Recognition rather than recall, and help where it's needed [NNG-H6] [NNG-H10]. Feedback for every action [NNG-H1].
- **Fix:** Either let arrows and Shift+arrows work on a focused card without lifting (Space only for 'pick up and carry'), or show the hint as visible text in the Arrange bar: 'Space to pick up · arrows to move · ⇧ arrows to resize · Esc to put back'. Change the tooltip to 'Drag to resize · Space, then ⇧ + arrow keys'. When Shift+arrow is pressed on a card that isn't lifted, show 'Press Space to pick up the card first' in the status.

### R8 · 2 Minor · Show all sheet: focus stays behind it and the wheel scrolls the page underneath (caused by this round)
- **Element:** Days › any card › 'Show all N' sheet, at macbook 1440×900, light
- **Evidence:** Confirmed
- **Problem:** Clicking 'Show all' opens the sheet over the card, but focus stays on the Show all button. render() refocuses that button after placeOverlays(). The next Tab goes to page controls hidden under the sheet, which keyboard users can't see. When the sheet's list reaches its end, the wheel moves on to the page. The sheet is pinned in place, so its card scrolls away from it. Esc closing it and returning focus does work.
- **Principle:** Focus order and focus not hidden: opening a dialog moves focus into it [WCAG-2.4.3] [WCAG-2.4.11]. Overlays contain their scroll [MDN-OVERSCROLL].
- **Fix:** After placeOverlays(), focus the sheet's heading or first row (give the heading tabindex=-1). Either make the sheet a real modal (aria-modal=true, the rest of the page inert, Tab wrapping) or anchor it to the card so it scrolls with it. Add overscroll-behavior: contain to the sheet's list.

### R9 · 2 Minor · Dragging a card doesn't scroll the page near the window edge (caused by this round)
- **Element:** Arrange › pointer drag of a card, Many widgets (55 rows tall), at every size
- **Evidence:** Likely
- **Problem:** The pointer drag code has no auto-scroll. To move a card from the top of a 55-row page to the bottom, Morgan has to drop it, scroll, and drag again several times, with the grid reflowing after each drop (see R1). I found this in the code but didn't drive it to the window edge.
- **Principle:** Frequent tasks shouldn't need workarounds; drags behave as on the platform [NNG-H7] [HIG-MACOS].
- **Fix:** While dragging, when the pointer is within 48px of the top or bottom of the scroll area (below the sticky Arrange bar), scroll .main by an amount that grows with how close it is, up to about 20px per frame. Keep the ghost under the pointer as it scrolls.

### R10 · 2 Minor · A sideways arrow key can move the card down several rows (caused by this round)
- **Element:** Arrange › lifted card › ArrowLeft, Moving by keyboard scene, at macbook
- **Evidence:** Confirmed
- **Problem:** Pressing ArrowLeft three times on a lifted card moved it from row 9 to row 13. The card hit a neighbour and was pushed below it instead of trading places. The status message gives the new position, but a horizontal key causing a vertical move is unexpected, and it leaves gaps (R1).
- **Principle:** No surprises: the result matches the key [WCAG-3.2.2] [NNG-H4].
- **Fix:** When a horizontal move hits a neighbour, swap the two cards' positions if they fit, as dashboard editors do. Otherwise refuse the move and say 'No room to the left'. Never move the card on the other axis.

### R11 · 1 Cosmetic · Cards stretched to fill the default layout have large empty interiors (caused by this round)
- **Element:** Days › default layout › 'Agent time by project' (4×4 holding 3 bars), 'Reviews: verdicts' and 're-reviews' (widened to 6×4), at macbook
- **Evidence:** Confirmed
- **Problem:** settle() widens and stretches cards to close gaps. Several end up much larger than their content, with the bars filling only the top half. The page is tight, but the space is padding inside cards instead of more data.
- **Principle:** Every element earns its space [SCR-5] [NNG-H8].
- **Fix:** Before stretching a card, try to fill the gap with a neighbour that can use the space (a list or line card that has hidden rows). Limit stretching to 1 extra row for bars and number cards. If stretching is the only option, let bars grow in height to fill the card.

### R12 · 1 Cosmetic · Default cards show 'Custom' as their size (caused by this round)
- **Element:** Card menu › Size submenu, e.g. 'Waiting on you' 4×4, at macbook
- **Evidence:** Confirmed
- **Problem:** Most cards in the default layout aren't at a preset size, so the Size submenu marks them 'Custom' even though Morgan never sized them. This makes it hard to tell which cards he has changed.
- **Principle:** The user's words for status [NNG-H2] [NNG-H1].
- **Fix:** Label cards that are still at their automatic size 'Auto · 4 × 4' and keep 'Custom' for sizes Morgan set. Add 'Auto' as the first option in the submenu, so he can go back.

### R13 · 1 Cosmetic · The loading state keeps the 'over goal' colour and old timestamps (caused by this round)
- **Element:** Many widgets › loading › 'CI failures' card
- **Evidence:** Confirmed
- **Problem:** While loading, the card shows skeletons but keeps its orange over-goal border and the old timestamp, so it reports a status that hasn't loaded yet.
- **Principle:** Visibility of system status: don't show stale status while loading [NNG-H1].
- **Fix:** While a card is loading, drop the status border and replace the timestamp with 'Loading…' or a skeleton bar.

### R14 · 2 Minor · Sidebar goal text is covered at 200% text (already there)
- **Element:** Sidebar › Active goals › 'Sign-in with passkeys' under '5 of 9', 200% text, macbook
- **Evidence:** Confirmed
- **Problem:** At 200% text the goal name runs under its count, so part of it is hidden. Outside this round's scope; I saw it in passing.
- **Principle:** Resize text with nothing lost [WCAG-1.4.4].
- **Fix:** Give the goal name min-width:0 with text-overflow: ellipsis and a full-name tooltip, or let the count wrap below the name when the text is large.

## What works

- Card size comes from the grid, and content adjusts to it (rows, axis, Show all). A size Morgan chooses doesn't jump when the data changes, which was a stated requirement.
- The default Days and Many widgets layouts pack completely: every column ends on the same row at 12 columns.
- The keyboard model (Space to lift, arrows to move, Shift+arrows to resize, Esc to put back, Shift+F10 for the card menu with a Size submenu) works and announces each step in the Arrange bar's live status. Limit messages ('can't get wider than 8 columns') and the W×H badge are clear.
- Presets plus Custom in the Size submenu, the Undo toast with ⌘Z, and the Card sizes reference page with each type's min, max and preset sizes answer 'what does each card look like at each size'. Loading keeps every card at its size.

## Not checked

- The composition audit script (shared/composition/audit.mjs) was not run. Composition was judged from screenshots and the measured fill.
- laptop-hd, laptop-125 and desktop-fhd were not inspected one by one. desktop-qhd was screenshotted but not inspected in detail.
- VoiceOver output and a real native macOS build: this is an HTML prototype, so focus rings, menus and the menu bar are web stand-ins.
- macOS menu bar commands for Arrange and card sizes, and F6 pane cycling.
- Auto-scroll while dragging (R9) was read from code, not driven to the window edge.
- Real data changes while a card is at a fixed size: data is static in the prototype.
- Trackpad pinch, touch and motion or animation of the reflow.
- 320-wide reflow does not apply, since the app's minimum window is 720×480.
- One reviewer finds only some of the problems; a second reviewer or a usability test with Morgan arranging 20+ widgets will find more [NNG-HE].
