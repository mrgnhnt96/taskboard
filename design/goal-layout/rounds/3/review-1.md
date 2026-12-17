## Verdict

I reviewed the macOS Goal page as a canvas build (an HTML stand-in for the GPUI app) and used it with real mouse and keyboard input from the driver. Sizes: every preset (desktop-qhd 2560×1440, desktop-fhd 1920×1080, macbook-15, macbook 1440×900, laptop-hd 1366×768, snap-half 960×1080, short 1366×600, min-window 900×560), in Planned and Running, with the task panel open and closed. At min-window I also checked 200% text and dark mode, with the terminals popover and Undo snackbar open. `inspect` ran at every size. No contrast failures in light or dark, including the inverted snackbar. No clipping at 200% text. The only small targets (breadcrumbs, Outcome not met) pass 2.5.8 by spacing.

The round does what the owner asked. The duplicate 'G66 quill' row is gone. Start now sits on the breadcrumb line, which saves about 40 px. Each run fact now has a tooltip that explains it. 'Up to 2 terminals' opens a small stepper. When the panel narrows the page below 1180 px, the side column turns into Tasks / Activity / Notes / Made from / Backlog tabs, which answers 'how do I see this stuff'. Blurred, the header reads cleanly at every size: breadcrumbs and Start on one line, then the title, facts, progress and waves. It looks organised, not cluttered.

Counts: 0 Catastrophe, 1 Major, 5 Minor, 3 Cosmetic, all caused by this round. The top problem: the side tab you picked survives closing the panel. So the next time you click a wave row, the panel opens, the waves disappear behind the Activity (or Notes) tab, and keyboard focus is lost. Next most important: the terminal count's readouts disagree with each other ('2 of 1 terminals in use', 'Up to 1 terminals', and a trigger that keeps the old number while the popover shows the new one). Also, Undo only takes back the last step, has a fixed 8 s timeout and is 16 Tab stops away.

## Findings

### R1 · 3 Major · Clicking a wave row can hide the waves: a side tab picked earlier comes back when the panel opens (caused by this round)
- **Element:** Goal › body › tabs (#tabs) and waves, macbook 1440×900 (and any size where opening the panel makes the page narrower than 1180 px), Running and Planned, light
- **Evidence:** Confirmed
- **Problem:** Steps, all with real input at 1440×900: with the panel open, click the Activity tab, close the panel with ×, then click the T1290 row. The panel opens on T1290, but the page snaps back to the Activity tab. The waves, including the row just clicked, are display:none, and keyboard focus falls to body. The tab choice is kept while the page is wide and no tabs show, so the user can't see that a tab is still selected.
- **Principle:** No unexpected change of context [WCAG-3.2.2]; focus order keeps the user's place [WCAG-2.4.3]; user control and freedom [NNG-H3]
- **Fix:** When openTask is called from a wave row, set tab = 'tasks' before drawTabs() so the row stays in view and keeps focus. Also reset tab to 'tasks' when the page grows to 1180 px or wider (no tabs visible). Keep the chosen tab only while the tabs stay visible. When a task is opened from a side-section link (Activity's T1285), keep that section's tab and leave focus on the link.

### R2 · 2 Minor · The terminal count's readouts disagree: '2 of 1 terminals in use', 'Up to 1 terminals', and a trigger that lags the popover (caused by this round)
- **Element:** Goal › header › facts line › #termbtn, terminals popover (#tcount) and snackbar, macbook 1440×900, Planned and Running
- **Evidence:** Confirmed
- **Problem:** Pressing + moves the popover to 3 and the snackbar says 'Up to 3 terminals', but the trigger beside it still says 'Up to 2 terminals' until the popover closes. That is the same fact shown three times, disagreeing. In Running, the in-use number is fixed at 2, so lowering the limit to 1 gives '2 of 1 terminals in use'. At 2 it says '2 of 2 terminals in use' while the progress line says '3 working'. At 1 every label reads 'Up to 1 terminals'. The popover also doesn't say what happens to running tasks when the limit drops below the number in use.
- **Principle:** One fact, one place [SEC-7]; visibility of system status [NNG-H1]; match the real world [NNG-H2]
- **Fix:** Call drawRun() inside setTerms() so the trigger updates with each step. Take the in-use number from the data (count Working tasks) instead of the literal 2, and make it agree with the 'N working' count. Pluralise: 'Up to 1 terminal', '1 of 1 terminal in use'. In Running, when the new limit is below the number in use, add to the popover's note: 'Running tasks finish; no new task starts until fewer than N are running.'

### R3 · 2 Minor · Undo only reverts the last step, times out after a fixed 8 s, is hard to reach by keyboard, and drops focus (caused by this round)
- **Element:** Goal › Undo snackbar (#snack, #snack-undo), macbook 1440×900 and min-window 900×560, light and dark
- **Evidence:** Confirmed
- **Problem:** Clicking + four times (2→6) and then Undo leaves 5, not 2: each step replaces the undo with 'one step back'. The snackbar hides after a fixed 8 s, and hovering or focusing it doesn't hold it. From the stepper, the Undo button is the last tab stop on the page (24th at min-window, after every wave row), so a keyboard user can't reach it in time. After Undo, focus falls to body. If the popover is still open (keyboard path), its count is left stale.
- **Principle:** Undo holds up: lasts long enough, can be extended, and returns focus [WCAG-2.2.1] [NNG-H3] [WCAG-2.4.3]
- **Fix:** Keep the value from before the popover opened as the undo target, so Undo returns to it ('Terminals 6 · was 2 · Undo'). Show one snackbar after the popover closes, not one per step. Pause the timeout while the snackbar is hovered or focused, and raise it to 10 s. Add Cmd+Z while the snackbar shows. After Undo, move focus to #termbtn, and refresh #tcount if the popover is open.

### R4 · 2 Minor · The terminals popover loses or hides keyboard focus: at a limit, and when tabbing out (caused by this round)
- **Element:** Goal › terminals popover (#termpop) › + / − buttons, macbook 1440×900, Planned and Running
- **Evidence:** Confirmed
- **Problem:** Focus opens on +. Pressing Enter up to 6 disables +, and focus drops to body; the same happens with − at 1. After a mouse click on the disabled −, focus left the page root and Esc no longer closed the popover. Tab from + goes on to 'Outcome not met', then the Tasks tab and the Wave 1 header, while the popover stays open on top of them ('covered' in inspect). So the focused element sits hidden under the popover.
- **Principle:** Focus order [WCAG-2.4.3]; focus not obscured [WCAG-2.4.11]; dialogs keep or return focus [desktop:APG-DIALOG]
- **Fix:** Don't disable the stepper ends with the disabled attribute. Use aria-disabled='true' and ignore the click, so focus stays on the button; or move focus to the other button when one hits its limit. Close the popover on focusout when the new focus is outside #termpop and #termbtn (closeTerms(false)). Alternatively, make it a native-style macOS popover that closes on any outside click or focus change. Expose the stepper as one role='spinbutton' with aria-valuenow, aria-valuemin='1' and aria-valuemax='6', so Up and Down arrows change it.

### R5 · 2 Minor · The new run-fact explanations exist only as hover title tooltips (caused by this round)
- **Element:** Goal › header › facts line › 'Side by side' / 'In order, by wave', 'Review stop after wave 2', 'Terminals close when done', 'Jira on', all sizes
- **Evidence:** Confirmed
- **Problem:** The owner asked for helpful tooltips, and the wording is now helpful. But it sits in title attributes on non-focusable spans, so a keyboard or VoiceOver user can't reach it. It appears only after the system hover delay, can't be hovered or kept open, and isn't shown on touch. The Jira tip still ends 'Turn it off with Claude or tb.', the kind of 'set through the CLI' line the owner asked to drop, and 'tb' is jargon.
- **Principle:** Hover content is dismissible, hoverable and persistent [WCAG-1.4.13]; keyboard access to all content [WCAG-2.1.1]; help in context [NNG-H10]
- **Fix:** Make each fact a focusable tooltip trigger (tabindex='0', aria-describedby pointing at a tooltip element). Show the tooltip on hover and on focus, after about 500 ms, keep it open while hovered, and close it on Esc. In GPUI, use the native tooltip, which shows on hover and keyboard focus. Change the Jira tip to 'Each task gets a Jira ticket that moves with it through review and merge.'

### R6 · 2 Minor · The goal tabs have no tab panels (caused by this round)
- **Element:** Goal › #tabs (role=tablist) and #body, any page below 1180 px (macbook 1440×900 with panel open, laptop-hd, short, min-window)
- **Evidence:** Confirmed
- **Problem:** The tabs have role=tab with aria-selected and roving tabindex, and the arrow, Home and End keys work. But no element has role=tabpanel, and the tabs have no aria-controls. So VoiceOver announces a tab list whose content isn't tied to it, and there is no panel to jump to.
- **Principle:** Name, role, value [WCAG-4.1.2]; structure [WCAG-1.3.1]
- **Fix:** Give #body role='tabpanel', aria-labelledby set to the selected tab's id, and tabindex='0' when a tab with no focusable content is shown. Give each tab an id and aria-controls='body'. Above 1180 px, where the tabs are hidden, remove role='tabpanel'.

### R7 · 1 Cosmetic · In Running, the terminals popover opens away from its trigger (caused by this round)
- **Element:** Goal › facts line › #termpop, Running, macbook 1440×900 and min-window
- **Evidence:** Confirmed
- **Problem:** .termpop is placed at left:0 of .facts, under 'Est 6h · Running 2h 10m', while the '2 of 2 terminals in use' button sits about 190 px to the right. The popover doesn't read as belonging to the control that opened it.
- **Principle:** Proximity and grouping [SEC-2]; consistency with macOS popovers [HIG-MACOS]
- **Fix:** Place the popover from the trigger: wrap #termbtn and #termpop in an inline-block span with position:relative and set .termpop { left: 0 } on it. Or compute left from termbtn.offsetLeft in openTerms(), clamped so the 248 px popover stays inside .content.

### R8 · 1 Cosmetic · The Activity tab has no count when every other tab has one (caused by this round)
- **Element:** Goal › #tabs › 'Activity', any page below 1180 px, Planned and Running
- **Evidence:** Confirmed
- **Problem:** The tabs read 'Tasks 11 · Activity · Notes 4 · Made from 4 · Backlog 3'. A tab with no count reads as empty or broken next to the others.
- **Principle:** Consistent labels [SEC-6]; consistency [NNG-H4]
- **Fix:** Either drop the counts from all side tabs and keep only 'Tasks 11', or give Activity a meaningful count, such as unread or today's entries ('Activity 7'). Don't mix the two.

### R9 · 1 Cosmetic · The loading skeleton still draws the removed ids row and no header row or tabs (caused by this round)
- **Element:** Goal › Loading state (#loading), all sizes
- **Evidence:** Confirmed
- **Problem:** The skeleton still has a 120×14 px line for the 'G66 quill' row that this round removed. It has no 32 px row for the breadcrumbs and Start, and no tab strip below 1180 px. When the goal loads, the content shifts up and the tabs appear.
- **Principle:** The skeleton predicts the layout [NNG-H1] [mobile:NNG-SKELETON]
- **Fix:** In #loading, replace the first two blocks with one flex row: a 180×14 px block, then a 64×32 px block pushed right with margin-left:auto. Below 1180 px, add a 360×32 px tab-strip block above .body, matching .gtabs.

## What works

- All five owner notes are handled. The breadcrumbs and Start share one line, so the duplicate G66/quill row is gone. The tooltips now explain each fact rather than say where to change it. Below 1180 px the side sections are tabs, so Activity, Notes, Made from and Backlog stay reachable at 1440 and 1366 with the panel open.
- The tabs follow the keyboard model: one tab stop, Left and Right wrap, Home and End work, and Tab moves into the selected section's links. In tab view, Notes and Backlog drop their own Show/Hide.
- The terminals stepper is small, opens with focus inside it, closes on Esc and on an outside click (returning focus to the trigger), and explains its effect ('Takes effect when the next task starts'). The snackbar has role=status, so changes are announced.
- No contrast, clipping or overlap failures at any preset, at 200% text or in dark mode, including the inverted snackbar and its Undo button.

## Not checked

- The real GPUI build, VoiceOver output and macOS full keyboard access. This is an HTML prototype, and native title tooltips don't render headless, so I couldn't see what the tooltips look like or how long they take to appear.
- What the CLI and Claude actually do with a changed terminal count (persistence, conflicts with a change made in the CLI at the same time). The prototype stores it in a page variable.
- LESSONS L5 says run settings are read-only. The owner has now asked for the terminal count to be changeable here, so the lesson needs an exception for terminals. It is noted here, not raised as a finding.
- Loading and Didn't load were not driven at every size. R9 comes from the markup.
- Start/Pause, More ways to start, More and the breadcrumbs are stubs, so their flows weren't walked. The task panel's divider wasn't driven; this round didn't change it.
- R6 from last round (empty background at 2560 with the panel open) is still there, left as is on purpose, and not re-rated.
- Out of scope but noticed: in Running, the progress line says '3 working' while the run line says '2 of 2 terminals in use' (see R2). 'Review stop after wave 2' still appears both in the facts line and in the Wave 2 header.
- Motion and reduced motion for the snackbar and popover.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
