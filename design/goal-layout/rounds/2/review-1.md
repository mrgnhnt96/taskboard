## Verdict

macOS Goal page (canvas build, an HTML stand-in for the native GPUI app), driven with real mouse and keyboard input. Sizes: desktop-qhd 2560×1440, desktop-fhd 1920×1080, the owner's 1724×976, macbook-15 1680×1050, macbook 1440×900, laptop-hd 1366×768, snap-half 960×1080 (dark, 200% text), min-window 900×560 and short 1366×600 (dark). States: Planned and Running at each size, with the task panel open and closed. `inspect` ran at every size, and the composition audit and blur ran at 1724. The round does what the owner asked. The How it runs popover is gone, so last round's R1 and R4 no longer apply and the 35-device list is gone too. The run facts are now plain read-only text ('Up to 2 terminals · Side by side · Terminals close when done · Jira on'), and the Jira On/Off control is removed. A new Activity box now fills the side column in both states, and the column is always there when the page is ≥1180 px wide. Blurred at 1724 (Running, panel closed), the page reads in order: title, facts, progress bar, then the wave cards as the main mass, with a quieter Activity/Notes/Backlog column beside them. It looks organised, not cluttered. No contrast failures in light or dark mode. No clipping or overlap at 200% text. The only small targets (breadcrumbs, the quill chip, Outcome not met) pass 2.5.8 by spacing. Counts: 0 Catastrophe, 0 Major, 2 Minor, 4 Cosmetic. The top problem was caused by this round. In Planned, the side column holds only three lines of Activity, so most of the empty space the owner asked about is still there, now below the box. Between 1180 and 1420 px of page width the column also squeezes the waves, so every row grows a second line that just says 'Ships one PR'.

## Findings

### R1 · 2 Minor · Planned: the side column adds little and makes every row taller (caused by this round)
- **Element:** Goal › body › side column (Activity) and wave rows, Planned. Seen at 1724×976 with the panel open (page 1244 px), 1366×600 with the panel closed, and 2560×1440
- **Evidence:** Confirmed
- **Problem:** The owner's question was what could fill the empty space beside the waves. In Planned the answer is a three-line Activity box ('Plan reviewed…', '11 tasks planned…', 'Goal made from 4 backlog items'). Below it, the 330 px column is empty for about 450 px at 1724 and about 480 px at 2560. Notes and Backlog have content but only appear in Running. Taking 346 px for that box moves rows into the 1180–1420 px layout, where 'Ships one PR' drops under each title. That makes all 11 rows about 58–63 px tall instead of 44–48 px, so a 976 px window shows 2 waves instead of 3. The second line says the same thing on every row. The owner already said expanding rows adds little.
- **Principle:** Everything earns its place [SCR-5]; one fact, one place: an identical value repeated 11 times [SEC-7]; fill side white space with useful content [LESSONS L3]; aesthetic and minimalist design [NNG-H8]
- **Fix:** In Planned, fill the column with what the planned goal already has. Show the Backlog box with the 4 source items the goal was made from. Show the plan review's open finding with a link to it, and Notes when there are any. Show only the row outcome that differs from the default: drop 'Ships one PR' from the row and show an outcome only when a task ships something else, such as 'No PR' or '2 PRs'. With that, rows stay one line at every width and the 1180–1420 px rule that wraps .ships can be deleted.

### R2 · 2 Minor · Opening a task from Activity moves focus to the wave row and loses the reader's place (caused by this round)
- **Element:** Goal › side column › Activity › task ref buttons (T1285, T1284…), Running. Seen at 1724×976 (docked panel), and at 1440×900, where the column sits below the waves
- **Evidence:** Confirmed
- **Problem:** With the keyboard: Tab to Activity's 'T1285' and press Enter. The panel opens, and focus jumps to the T1285 row in Wave 1. The next Tab goes to the T1287 row, not to the next Activity entry, so reading through the activity means tabbing back into the column each time. At 1440 the page scrolled 44 px or more back up to the row, so a pointer user also loses the Activity list from view after a click.
- **Principle:** Focus order keeps the user's place [WCAG-2.4.3]; no unexpected change of context [WCAG-3.2.2]; user control [NNG-H3]
- **Fix:** In openTask, take the element that opened it. When the panel docks (page ≥ 1180 px, not modal), leave focus on that element and only add .sel to the row; don't call row.focus() or scroll. Keep moving focus to the panel's close button in the overlay (modal) case. On close, return focus to the Activity entry that opened the task, not to the row.

### R3 · 1 Cosmetic · Task refs look three different ways in one view (caused by this round)
- **Element:** Goal › side column › Activity refs (accent, mono, links), Notes 'Finding · T1284' (muted, plain text) and wave rows' .tref (muted mono), Running, all sizes
- **Evidence:** Confirmed
- **Problem:** The same kind of thing, a task ref, is a blue link in Activity, plain grey text in Notes, and grey mono text in the rows. People can't tell from the look which refs open the task, and the Notes refs, which are just as useful, can't be clicked.
- **Principle:** Consistency and standards [NNG-H4]; one look per role [SEC-4]
- **Fix:** Make every task ref in the side column a .tl link button, including the Notes 'Finding · T1284' and 'Finding · T1285' labels, all opening the task panel. Or style Activity refs the same muted mono (var(--muted), 11px) and keep the link behaviour with an underline on hover only. Either way, one style for one role.

### R4 · 1 Cosmetic · The loading skeleton doesn't reserve the side column, so the layout jumps when the goal loads (caused by this round)
- **Element:** Goal › Loading state (#loading), page ≥ 1180 px (1724, 1920, 2560, or 1366 with the panel closed)
- **Evidence:** Confirmed
- **Problem:** The side column is now always there at these widths, but the skeleton is one full-width column with a 220 px block. When the goal loads, the wave cards shrink by 346 px and a column appears beside them, which reads as a jump.
- **Principle:** Visibility of system status: the skeleton predicts the layout [NNG-H1] [mobile:NNG-SKELETON]
- **Fix:** In #loading, wrap the 220 px block in the same .body grid as the goal, and add a second skeleton cell: 330 px wide, 160 px tall, radius 10 px. The container query then gives the same two columns at ≥ 1180 px and one column below.

### R5 · 1 Cosmetic · Read-only run facts don't say where to change them (caused by this round)
- **Element:** Goal › header › facts line (#runtext), Planned and Running, all sizes
- **Evidence:** Confirmed
- **Problem:** 'Up to 2 terminals · Side by side · Terminals close when done · Jira on' looked like settings and used to open a popover. Now it is plain text, and nothing says these values are set through Claude or the CLI. A user who wants Jira off doesn't know where to go.
- **Principle:** Help in context [NNG-H10]; recognition rather than recall [NNG-H6]
- **Fix:** Add a tooltip on hover over #runtext: 'Set through Claude or the taskboard CLI'. Or add a trailing muted 'Change with Claude' link, set in var(--muted) at 12 px, that opens the docs. Keep it text, not a control that looks editable.

### R6 · 1 Cosmetic · About 300 px of empty background between the content and the task panel at 2560 (already there)
- **Element:** Goal › page content, desktop-qhd 2560×1440, Planned and Running, task panel open
- **Evidence:** Confirmed
- **Problem:** The content stops at max-width 1466 px and is aligned to the left. fitPanel grows the panel only up to 720 px. That leaves a band of about 300 CSS px of empty background (content right edge 1599, panel left edge 1891 on screen at 0.96 scale). This is what's left of last round's R6.
- **Principle:** Large displays show more with less nesting [HIG-MACOS]; side white space [LESSONS L3]
- **Fix:** When the page is wider than 1466 + 72 px, centre .content with margin-inline: auto so the gap splits evenly on both sides. Or let the side column grow from 330 px up to 420 px: grid-template-columns: minmax(0,1fr) clamp(330px, 22vw, 420px).

## What works

- The owner's two settings comments are fully handled. The Devices list is gone, and Jira and the other run settings are plain read-only text in the facts line, so last round's popover problems (R1, R4) are gone with it.
- Activity in Running answers 'what happened while I was away' with times, and each entry's task ref opens the task panel. The column is ordered Activity, Notes, Backlog, and below 1180 px it drops under the waves in a planned order.
- No contrast failures in light or dark mode. No clipping or overlap at 200% text at 960×1080. Esc closes the panel and returns focus to the row. Below 1180 px the panel is modal, with a scrim and the page made inert, which fixes last round's R2.

## Not checked

- Real GPUI rendering, VoiceOver output and macOS full keyboard access. This is an HTML prototype, and screen-reader output for the Activity list (each li is set to display: contents) and the time stamps wasn't checked.
- 'Show earlier', Start/Pause, More ways to start, More, the breadcrumbs, the quill chip, Open in its own window and the panel tabs are stubs with no behaviour, so their flows weren't walked.
- The task panel divider's drag and keys weren't driven this round, because the round didn't change them.
- Data states beyond the four presets: an empty Activity, very long activity text, many notes. Motion and reduced motion. Real load timing.
- Loading and Didn't load weren't re-driven at every size. R4 comes from the markup.
- Out of scope but noticed, both already going to separate tasks: Planned still shows 'Outcome not met · 1 miss' in the warning colour, and the facts line has 'Review stop after wave 2' while the Wave 2 header says 'Review stop after this wave', the same fact in two places.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
