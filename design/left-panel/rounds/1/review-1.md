## Verdict

This is a macOS native GPUI app, reviewed as a desktop pointer-and-keyboard window. I drove the ultrahand canvas build with real input at 1440×900, 1366×600, 900×560, 960×1080 and 2560×1440, in all four states, in light and dark, and at 200% text. The redesign answers all three requests. The seven page rows are now one icon strip above the footer, with names available behind a chevron. Active goals take all the spare height in two groups, "Waiting on you" and "In progress", with sticky headers. Settings is now a gear icon with a ⌘, tooltip. About 3.5 goals fit today. In this design all 14 fit at 1440×900, about 8.5 at 1366×600 and about 7 at 900×560. On the blurred screen the panel reads as organised: the Needs you row with its orange badge and the orange stopped rows draw the eye first, and the chrome (page strip, status line) is quiet. I measured no text contrast failures in light or dark, and no target under 24 px. Counts: 0 Catastrophe, 1 Major, 7 Minor, 1 Cosmetic. The top problem is width: the panel stays a fixed 280 px at every window size, so goal names cut off at 15–25 characters ("G225 Gmail unsubscri…") even at 2560 wide, where the page column is mostly empty. The owner can now see many goals but still can't read what most of them are.

## Findings

### R1 · 3 Major · Goal names cut to a fragment because the panel is a fixed 280 px at every window size
- **Element:** Needs you and Goal › Panel › Active goals › every goal row's name, at all sizes (worst with "48m ago · stuck" beside the name). Already there: today's panel is 248 px and also truncates, and this round didn't fix it.
- **Evidence:** Confirmed
- **Problem:** At 1440×900, 1366×600 and 2560×1440 the names cut off at 15–25 characters ("Get thealleyway.info mea…", "Picto: take payments th…", "G225 Gmail unsubscri…"). inspect counts up to 346 px of each name hidden. At 2560 wide the page column has more than 1500 px of empty space while the goals the owner called "the main priority" stay unreadable. Telling goals apart takes hovering one row at a time.
- **Principle:** Recognition rather than recall [NNG-H6]; the work dominates [SCR-1]; large displays should show more [HIG-MACOS]
- **Fix:** Size the panel from the window: 280 px below 1280 wide, 320 px from 1280, 360 px from 1680, or make the right edge a draggable splitter (240–420 px, remembered). Also let the name wrap to two lines (line-clamp: 2) and move the "4m ago" stamp to line 2 beside the bar, so line 1 is ref + name only. At 320 px that shows about 2 × 34 characters, which covers 13 of the 14 real goal names.

### R2 · 2 Minor · Hot usage loses its words in the Problem state at every window width
- **Element:** Needs you › Panel › Status line › Usage, Problem state, at 900×560 and also at 2560×1440 (footer gets the classes fold1 and fold2)
- **Evidence:** Confirmed
- **Problem:** When the health line reads "The board is slow · +2 more", the footer first folds Work hours to a clock icon, then hides "0% left". Because the panel width never changes, this happens on every window size. Being out of usage then shows only as a red pill, a colour-only signal for a fact that stops agents working.
- **Principle:** Use of colour [WCAG-1.4.1]; visibility of system status [NNG-H1]
- **Fix:** Shorten the health text before hiding usage: drop "· +2 more" to a "+2" badge, then truncate "The board is slow" with an ellipsis. Keep "0% left" in words whenever the usage is hot. If it still doesn't fit, give health its own row above the status line in the Problem state only.

### R3 · 2 Minor · Open goal and current page are marked by an almost invisible fill
- **Element:** Goal › Panel › Active goals › G341 row (aria-current), and Needs you › Panel › Needs you row, in light mode
- **Evidence:** Confirmed
- **Problem:** The selected fill --accent-soft #e8eefd sits on the panel's #eceff3 at about 1.01:1. On a goal row the only real cue is a bold name, and the stopped rows' orange bold second lines compete with it, so finding the open goal in a list of 14 means reading names. Today's app uses a white card with a shadow, which shows more clearly. Caused by this round.
- **Principle:** Non-text contrast for state indicators [WCAG-1.4.11]; visibility of system status [NNG-H1]
- **Fix:** Use --card (#ffffff) with a 1 px --border-2 outline for the selected row, as today. Or add a 3 px --accent (#3563e9, 4.4:1 on #eceff3) bar on the row's leading edge. Keep the bold name.

### R4 · 2 Minor · The page strip is unlabelled icons with bare numbers
- **Element:** Needs you and Goal › Panel › Pages strip (Projects 17, Goals 14 plus a dot, Backlog 315, Ideas, Days 5, Releases), at every size, with names folded (the default)
- **Evidence:** Confirmed
- **Problem:** Six outline icons sit over the numbers 17, 14, 315 and 5, and two icons have no number. Which number is which page, and what the orange dot on Goals means, takes a hover for each, with a 500 ms tooltip delay. A folder, a target and an inbox don't name Projects, Goals and Backlog on their own. Caused by this round: moving the pages out of the way was right, but recall has replaced reading.
- **Principle:** Recognition rather than recall [NNG-H6]; icon-only controls need a widely known icon or a label [NNG-H2]
- **Fix:** Keep the strip, but show only counts that ask for action: Days 5 as an orange badge. Drop 17, 14 and 315, which the Goals list and the pages themselves show. Then the row reads as icons plus one alert. At heights of 900 and up, where the goal list has spare room, open the labelled list (28 px rows) by default, and keep the chevron to fold it.

### R5 · 2 Minor · One fact, three different counts: 8, 4 and 14 plus a dot
- **Element:** Needs you › Panel: Needs you badge "8", the "Waiting on you 4" group header, and the Goals icon's "14" with an orange dot ("4 stopped" in its tooltip). Default and Many states.
- **Evidence:** Likely
- **Problem:** "Waiting on you" appears three times, in different units (8 tasks, 4 goals, a dot) and three places, within 600 px. Without reading the tooltips, the owner can't tell whether 8 and 4 disagree. Caused by this round: the group header and the strip's dot are new.
- **Principle:** One fact, one place [SEC-7]; consistency [NNG-H4]
- **Fix:** Remove the dot and count from the Goals icon, since the group headers right above give both numbers. Rename the badge's accessible name and tooltip to "Needs you · 8 tasks" and the group to "Waiting on you · 4 goals", so the units are explicit.

### R6 · 2 Minor · At 200% text the panel stays 280 px, so names shrink to three or four letters
- **Element:** Needs you › Panel at 1366×600, Many state, text 200%
- **Evidence:** Confirmed
- **Problem:** Goal rows read "G349 Put T…", "G341 Task…" and "0 of 11 · ? N…". The 16 px page icons don't grow while their counts do, so "17 14 315" drift out from under their icons. The sticky "IN PROGRESS 10" header is cut in half above the strip. Already there: today's panel is also a fixed width.
- **Principle:** Resize text [WCAG-1.4.4]
- **Fix:** Set the panel width in rem (17.5rem, which is 280 px at 1×) with a max of 40% of the window. Size the page icons in em (1em). Apply R1's two-line wrap so names stay readable as the panel grows.

### R7 · 2 Minor · Search field edge is invisible against the panel
- **Element:** Needs you and Goal › Panel › Title bar › Search, in light and dark, at all sizes
- **Evidence:** Confirmed
- **Problem:** The white field (#ffffff) with an #e2e6eb border sits on the #eceff3 panel at about 1.1:1. In dark, #1a1f26 sits on #171c22. inspect flags it as a field-edge failure. The field reads as a faint smudge beside the traffic lights. Already there: today's search box uses the same card and border.
- **Principle:** Non-text contrast [WCAG-1.4.11]
- **Fix:** Give the field a 1 px border of #7a8593 in light (3.2:1 on #eceff3) and #6f7a88 in dark (--faint, about 3.6:1 on #171c22). Or use the native macOS search field's bezel, which meets 3:1.

### R8 · 2 Minor · Focus drops to the window after opening a goal from the keyboard
- **Element:** Needs you › Panel › Active goals › G341 row › Enter, at 1366×600
- **Evidence:** Likely
- **Problem:** After Enter on a goal row the Goal page opens, but focus lands on body. The next Tab starts again at Search, so walking down the goals with the keyboard means Tab, Tab, arrow back to the place every time. The canvas swaps screens, so this may be a prototype effect, but the build should keep focus.
- **Principle:** Focus order [WCAG-2.4.3]; keyboard [MS-KBD]
- **Fix:** After navigating from the panel, keep focus on the same row (now aria-current) in the new screen's panel, with its roving tabindex at 0.

### R9 · 1 Cosmetic · All clear shows a dead-end "No active goals" line
- **Element:** Needs you › Panel › Active goals, All clear state, at 960×1080
- **Evidence:** Confirmed
- **Problem:** The panel says "No active goals" in 12 px muted text above 650 px of empty space, with no way to the goals that are up next. Caused by this round: the empty text is new.
- **Principle:** Empty states with a way forward [mobile:NNG-EMPTY]; user control and freedom [NNG-H3]
- **Fix:** Make the line a link-styled row, "No active goals · 3 up next ›", that opens the Goals page (⌘3). When nothing is up next either, show only "No active goals". This keeps to the owner's no-filler rule because the row carries data.

## What works

- The work is now the largest part of the panel. At 1440×900 all 14 goals fit, and at 1366×600 about 8.5 do, against about 3.5 today.
- The goals group into "Waiting on you" and "In progress" with sticky headers. Each header sits above its members, as LESSONS L1 asks.
- The goal list takes one Tab stop, and Up, Down, Home and End move within it. Right-click, Shift+F10 and the Menu key all open the same context menu on the focused row. Esc closes it and returns focus to the row.
- The Settings gear has an accessible name, a tooltip showing ⌘, and a 28 px target. No control measured under 24 px, and no text failed contrast in light or dark.

## Not checked

- How GPUI renders it: native text metrics, the vibrancy of the transparent title bar, and where the real traffic lights sit. The canvas draws stand-ins.
- VoiceOver output, and whether the native app exposes these roles, names and the roving tabindex.
- Real trackpad momentum and rubber-banding in the goal list. A wheel and keyboard scroll moved only the list, as expected.
- The search overlay, the Settings window and the menu bar items (⌘1–⌘7). They are stubs or toasts in the prototype.
- Choosing a goal by right-click and Open its next task: toasts in the prototype.
- The composition audit script (audit.mjs). I read composition from screenshots and the blurred view instead.
- The macbook-15 and desktop-fhd presets were not inspected one by one. The panel is a fixed width, so they behave like 1440 and 2560.
- The loading state: the app's data load is not modelled.
- Out of scope, seen in passing: nothing notable in the right-hand page column.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
