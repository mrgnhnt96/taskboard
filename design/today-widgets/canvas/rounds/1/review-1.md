review: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/today-widgets/canvas/rounds/1/review-1.md · opus · 43 turns · 261s · $1.51, first turn 29747 cached / 2381 written · peak 131068
nimum window (medium), in light and dark mode and at 200% text, across all 8 screens and the loading, empty and down states. Evidence is Confirmed throughout: I read the markup and source (src/8-widgets.js) and measured with `inspect`. Blurred, the Days page reads as organised. The built-in Day column dominates on the left. Widget cards sit quietly in the right column like the built-in cards, and the over-goal PR card's orange outline is the only bright spot, which suits a warning. Arrange mode is clean: two labelled lists of handles, one primary button. Counts: 0 Catastrophe, 2 Major, 8 Minor, 3 Cosmetic. The top problem is the failed-run state. The blurred, aria-hidden copy of the old card still holds five keyboard focus stops (the chart, three PR links and 'Show all 7'), and they come before 'Show output'. So a keyboard user's focus lands on content they can't read. Close behind: after Approve, focus drops to the page body.

## Findings

### R1 · 3 Major · Blurred last value behind an error still takes keyboard focus
- **Element:** Widget states › Failed run › PRs I'm reviewing card › blurred last value (.w-stale) — all sizes, light and dark
- **Evidence:** Confirmed
- **Problem:** The blurred copy of the card is aria-hidden but not inert. Tab visits the 30-day chart, three PR links and 'Show all 7' inside it (stops 40–44 in inspect's focusOrder) before reaching 'Show output' (stop 45, flagged focus-up). Keyboard users land on blurred controls they can't read, and screen-reader users land on controls with no name, because the region is hidden.
- **Principle:** Focus order and focus visible; name, role, value for focusable content inside aria-hidden [WCAG-2.4.3] [WCAG-2.4.7] [WCAG-4.1.2]
- **Fix:** Add the `inert` attribute to `.w-stale` (it removes focus and hides from AT in one go) and keep aria-hidden. Then the card's Tab order is: More (⋯) → Show output.

### R2 · 3 Major · Approve drops keyboard focus to the page body
- **Element:** Widget states › New widget from tb › Flaky tests on main › Approve (1440×900, default state)
- **Evidence:** Confirmed
- **Problem:** Clicking Approve replaces the card with 'Running…' and removes the button. The driver reports focus on body afterwards. A keyboard user loses their place in a long page and has to Tab from the top. The 'Running…' line isn't in a live region, so only the toast confirms anything happened.
- **Principle:** Focus order after content changes; visibility of system status [WCAG-2.4.3] [NNG-H1] [WCAG-4.1.3]
- **Fix:** After approving, focus the widget's ⋯ button (`[data-card=flaky] [data-act=menu]`, using the same S.focusNext pattern as cmove). Give the card body role="status" so 'Running…' and then the first value are announced.

### R3 · 2 Minor · Over-goal warning state only shows in the right column
- **Element:** Today › Moved into the day › PRs I'm reviewing (left column) vs Today › Widgets at the bottom of the right column (1440×900)
- **Evidence:** Confirmed
- **Problem:** In the right column an over-goal widget gets an orange card outline. Moved into the left column, the same widget loses it (wCard adds `.over` only when `!wide`), leaving only the orange number and chip. The owner asked for the card itself to be in a warning state, and its look now depends on where the owner put it.
- **Principle:** Consistency: same state, same look [NNG-H4]; owner requirement 'card in a warning state when over it'
- **Fix:** Apply the warning treatment in both columns. Since the left column has no card border, mark it with a 3px orange left rule on the section plus the existing chip. Use one class, `.over`, regardless of `where`.

### R4 · 2 Minor · Undo after Arrange restores an older layout and throws away the arrange changes
- **Element:** Arrange › keyboard and drag moves, then ⌘Z or the Undo toast (1440×900)
- **Evidence:** Confirmed
- **Problem:** Moves made in Arrange mode (arrow keys or drag) aren't recorded in the undo stack. After a menu 'Move up', then an Arrange move of 'Agent hours by day' to Day details, ⌘Z restored the layout from before the menu move. That silently undid both changes under one label. Arrange also has no Cancel: Done is the only exit, so a session can't be discarded.
- **Principle:** User control and freedom: undo reverses the last action, not an earlier one [NNG-H3] [NNG-H5]
- **Fix:** Snapshot S.lay when Arrange opens. On Done, push one undo entry 'Arrange cards' and toast 'Layout saved · Undo'. Add a plain 'Cancel' button to the left of Done in the arrange bar that restores the snapshot (Esc with nothing lifted does the same).

### R5 · 2 Minor · Column names in menus ('Day', 'Day details') appear nowhere on the page
- **Element:** Today › any card › ⋯ menu › 'Move to Day' / 'Move to Day details'; Arrange › column headings
- **Evidence:** Confirmed
- **Problem:** Outside Arrange mode the two columns have no visible names, so 'Move to Day details' points at something the owner can't see. 'Day' also collides with the 'Day' tab right above the cards, so 'Move to Day' reads as 'move to the Day view'.
- **Principle:** Match the user's words; recognition rather than recall [NNG-H2] [NNG-H6] [NNG-H4]
- **Fix:** Name the columns by position everywhere: menu items 'Move to left column' / 'Move to right column', Arrange headings 'Left column' / 'Right column', and arrange-bar text 'PRs I'm reviewing · 2 of 5 in left column'.

### R6 · 2 Minor · Arrange bar shows key instructions, against the 'no instruction labels' rule
- **Element:** Arrange › Moving a widget with the keyboard › arrange bar message
- **Evidence:** Confirmed
- **Problem:** While a card is lifted, the bar reads '… · ↑ ↓ ← → move · Space drops · Esc puts it back'. That is an instruction label, which the product rules forbid. At 720 wide it wraps to a second line and grows the bar.
- **Principle:** Owner rule: no helper or instruction labels that show no data; aesthetic and minimalist design [NNG-H8]
- **Fix:** Keep only the data: 'PRs I'm reviewing · 2 of 5 in left column'. Leave the key hints in the handle's tooltip (already there) and in an aria-describedby on the handles, so screen-reader users still hear them.

### R7 · 2 Minor · At narrow widths Arrange shows two columns the page doesn't have
- **Element:** Arrange (both screens) and Today at 720×480 (minimum window)
- **Evidence:** Confirmed
- **Problem:** At 720 the Days page stacks into one column: the right column's cards follow 'Done on the day', so a 'bottom right' widget sits at the very end of a long page. Arrange still shows two side-by-side lists, so the order the owner sets doesn't match the order they read. The left/right choice has no visible effect at that width.
- **Principle:** Narrowing keeps a planned, recognisable order [SCR-6]; consistency [NNG-H4]
- **Fix:** At widths where the page is one column (the same breakpoint as .dcols), lay out Arrange as one list in reading order with a divider labelled 'Right column, shown after' between the two groups. Up/Down can then cross the divider, and Left/Right are disabled.

### R8 · 2 Minor · A widget waiting for your OK can't be declined
- **Element:** Widget states › New widget from tb › Flaky tests on main › card and ⋯ menu
- **Evidence:** Confirmed
- **Problem:** The only actions are Approve, Copy command and moving the card. If the owner doesn't want the command to run, the pending card stays on the Days page indefinitely, with an orange 'Waiting for your OK' pulling attention every day.
- **Principle:** User control and freedom: no dead ends [NNG-H3]
- **Fix:** Add 'Don't run' to the ⋯ menu (and as a plain button next to Approve) as part of the proposed owner action. It removes the pending widget, with a toast 'Removed Flaky tests on main · Undo'.

### R9 · 2 Minor · The last known value can't be read behind the error
- **Element:** Widget states › Failed run, last value blurred behind it › PRs I'm reviewing (1440×900)
- **Evidence:** Confirmed
- **Problem:** The blur is so heavy that neither the count (7) nor the PR list can be read, and the error box covers most of the card (inspect lists overlaps with the list rows). 'Last good run 11:42 AM' gives the time but not the value, so the owner loses the number they came for while the command is failing.
- **Principle:** Visibility of system status; recognition rather than recall [NNG-H1] [NNG-H6]
- **Fix:** Put the value in the error text: 'Last good run 11:42 AM · 7'. Keep the blurred backdrop as the owner asked, and keep the error box to the bottom ~40% of the card so the chart's shape stays visible above it.

### R10 · 2 Minor · PR titles truncate at 200% text with no way to read them
- **Element:** Today › PRs I'm reviewing › PR list rows (right column, 1440×900, 200% text)
- **Evidence:** Confirmed
- **Problem:** At 200% text, '#1258 Look up builds by task' loses 67px to an ellipsis and '#97 Retry a flaky upload' loses 8px. The row's tooltip says 'Open #1258 in the browser', not the title, so the clipped text can't be recovered.
- **Principle:** Resize text without loss of content [WCAG-1.4.4]
- **Fix:** Let `.w-list .t` wrap to two lines (`-webkit-line-clamp: 2`, no `white-space: nowrap`), and set the tooltip to the full title: 'Open #1258 Look up builds by task in the browser'.

### R11 · 1 Cosmetic · 'Over goal · under 5' reads as a contradiction
- **Element:** Today › PRs I'm reviewing › goal chip
- **Evidence:** Confirmed
- **Problem:** The chip puts 'Over' and 'under' side by side. At exactly 5, the code also shows 'Over goal', though 5 isn't over 5.
- **Principle:** Match the user's words [NNG-H2]
- **Fix:** Write 'Goal under 5 · 2 over' when over and 'Goal under 5' otherwise. Call 5 'at limit' or count it as over, but word the chip to match.

### R12 · 1 Cosmetic · 'History starts today' is a helper label where the chart would be
- **Element:** Today › Moved into the day › Flaky tests on main
- **Evidence:** Confirmed
- **Problem:** A new widget with one data point shows a sentence instead of a chart, which the product rules on helper labels discourage. It also leaves an empty band that makes the card look broken.
- **Principle:** Owner rule: no helper labels that show no data [NNG-H8]
- **Fix:** Draw the single point as a dot at the right edge of the chart area, with the 'Today' axis label. Or drop the chart area until there are two points, so the card is just the title, time and value.

### R13 · 1 Cosmetic · Loading skeleton doesn't match the Days layout
- **Element:** Today › loading state (1440×900)
- **Evidence:** Confirmed
- **Problem:** Loading shows the generic single-column list skeleton, centred, with no right column or widget placeholders. When data arrives the page jumps to two columns.
- **Principle:** Designed loading states [mobile:NNG-SKELETON] [NNG-H1]
- **Fix:** Use a Days skeleton: the stats strip, two grey blocks in the left column and five card-sized blocks in the right column (one per saved card position), widgets included.

## What works

- Widgets look and behave like the built-in cards: same header, ⋯ menu, right-click and Shift+F10 menu. They default to the bottom of the right column, as the owner chose, and the blurred screen stays calm.
- Keyboard moving in Arrange is solid. Space lifts a card, arrows move it, Esc puts it back, and an aria-live message gives the position ('2 of 5'). Pointer drags can be cancelled with Esc mid-drag (confirmed: order unchanged).
- The 30-day chart is a real slider. It takes Tab focus with a visible ring, ←/→/Home/End read a day through aria-valuetext ('Nov 16, 3'), and hovering shows the same readout. Past days show that day's value, window and list.
- The failed-run message says what broke in the command's own words ('gh: not logged in · run gh auth login') and when it will retry. 'Show output' opens a clear dialog with the exit code, command and stderr.

## Not checked

- Screen-reader output (VoiceOver): I checked roles, names and live regions in the markup only, not what is spoken.
- The native macOS app: this is a web prototype, so real menu-bar placement of 'Arrange cards ⌥⌘A', window resizing and GPUI rendering weren't checked.
- Presets laptop-125 (1536×864) and desktop-fhd (1920×1080) were not inspected one by one; I measured the largest, MacBook and minimum sizes.
- Approve in the 'down' state: my click hit an Approve on a different canvas screen, so the offline toast wasn't confirmed with real input (the code sets aria-disabled and an offline title).
- Contrast of the chart's dashed goal line and the area fill (non-text, 1.4.11): inspect doesn't measure SVG, and I didn't compute them by hand.
- Command running, failure and timing are simulated (setTimeout); real run latency and retry behaviour weren't checked.
- Motion and reduced-motion handling for the lift and drag animations.
- Seen outside scope (existing app): at 200% text the sidebar's goal rows overlap the footer items ('Faster sign-in' under 'Settings'), and the Search field overlaps the Planning card; at 720 wide the Timeline task names truncate.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
