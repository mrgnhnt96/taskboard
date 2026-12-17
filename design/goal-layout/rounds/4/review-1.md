## Verdict

Round 4 of the macOS Goal page does what the owner asked, and it adds no new problem above Minor. I reviewed a canvas build, an HTML stand-in for the GPUI app, and used it with real mouse and keyboard input. Sizes: desktop-qhd 2560×1440, desktop-fhd, macbook-15, macbook 1440×900, laptop-hd 1366×768, snap-half 960×1080, short 1366×600 and min-window 900×560. I checked Planned and Running with the task panel open and closed, and saw Loading once. At min-window I also checked 200% text and dark mode. I ran `inspect` at every size: no contrast, clipping or overlap failures. The only small targets are the 'Goals' and 'quill' breadcrumbs, which pass WCAG 2.5.8 by spacing.

**What changed.** 'Outcome not met · 1 miss' is now an 'Outcome 1 miss' tab next to Tasks, at every width. The counts read '0 of 11' when Planned and '2 of 11 · 3 working · 1 in review' when Running. Blurred, the page still reads in order: breadcrumbs and Start, title, facts, progress, tabs, then the work. The red '1 miss' is the one warm spot in the tab strip, which fits its job. The tab keys work (arrows, Home, End). Below 1180 px the side-section tabs still work after the refactor.

**Counts:** 0 Catastrophe, 0 Major, 2 Minor, 2 Cosmetic, all caused by this round.

**Top problem:** close the task panel while the Outcome tab is showing, and keyboard focus falls to the page body. The row that opened the panel is hidden under the Tasks tab, so focus has nowhere to return.

## Findings

### R1 · 2 Minor · Closing the task panel from the Outcome tab loses keyboard focus (caused by this round)
- **Element:** Goal › task panel › × (#tp-close) and Esc, with the Outcome tab selected; macbook 1440×900 and laptop-hd 1366×768, Planned and Running, light
- **Evidence:** Confirmed
- **Problem:** Steps, with real clicks: open T1290 from the Tasks tab, switch to Outcome, then close the panel with ×. Focus falls to body, because the T1290 row that opened the panel is now display:none. From the Tasks tab, the same close returns focus to the T1290 row. Since Outcome is now a tab at every width, this can happen on any window. A keyboard user has to start tabbing again from the top of the page.
- **Principle:** Focus order: closing a panel returns focus to a sensible place [WCAG-2.4.3]; user control and freedom [NNG-H3]
- **Fix:** In closeTask(), if the opener isn't rendered (opener.offsetParent === null or its closest .waves is hidden), focus the selected tab (#tabs [aria-selected=true]) instead. Do the same for side tabs below 1180 px.

### R2 · 2 Minor · At 1180 px and wider, the Tasks/Outcome tabs seem to control the side column too (caused by this round)
- **Element:** Goal › #tabs and #body (role=tabpanel) with .aside inside it; desktop-qhd, desktop-fhd, macbook-15, laptop-hd and macbook with the panel closed, both states
- **Evidence:** Confirmed
- **Problem:** The tab strip's underline runs the full content width, over the Activity / Notes / Made from / Backlog column. #body now always has role=tabpanel, labelled by the selected tab, and the aside is inside it. So the side column looks and reads as part of 'Tasks' or 'Outcome', but it never changes when you switch tabs. A VoiceOver user in the 'Outcome' panel hears Activity, Notes and Backlog as if they belonged to the outcome.
- **Principle:** Structure and relationships [WCAG-1.3.1]; name, role, value [WCAG-4.1.2]; grouping by space [SEC-2]
- **Fix:** Wrap #waves and #outcome in their own element and make that the tabpanel. Keep .aside a sibling, outside the tabpanel, at 1180 px and wider. Limit the tab strip's border to the main column: give .gtabs grid-column 1, or set its width to the waves column, which ends 16 px before the aside. Below 1180 px, keep the current single-panel behaviour.

### R3 · 1 Cosmetic · Without 'done', '2 of 11' depends on the bar's colours, and its aria-label is on an element that can't carry one (caused by this round)
- **Element:** Goal › progress line › #counts; Running at every size, and Planned '0 of 11'
- **Evidence:** Confirmed
- **Problem:** '2 of 11 · 3 working · 1 in review' sits next to a three-colour bar with no legend. '2 of 11' could be read as 2 started or 2 working, and only the green segment hints that it means done. The fix moves the word into aria-label on a <b>. ARIA doesn't allow a name on a generic element, so VoiceOver mostly ignores it. The meaning reaches screen readers only through the bar's role=img label.
- **Principle:** Use of colour isn't the only signal [WCAG-1.4.1]; match the real world [NNG-H2]; name, role, value [WCAG-4.1.2]
- **Fix:** Keep the owner's shorter text, but put an 8 px dot before each count in its bar colour (green, teal, blue), so the bar is its own legend. Add a tooltip on the count: '2 of 11 tasks done'. Replace aria-label on <b> with a visually hidden suffix: <b>2 of 11</b><span class="sr"> done</span>.

### R4 · 1 Cosmetic · A miss row on the Outcome tab looks like plain text (caused by this round)
- **Element:** Goal › Outcome tab › Misses › B430 row (.misses button); every size, light and dark
- **Evidence:** Confirmed
- **Problem:** The B430 row is a button that opens the issue, but at rest it's a plain line of text, with a background only on hover. Nothing says it can be opened. The old menu item read clearly as a choice, so this round is a small step back.
- **Principle:** One look per role; something you can click looks clickable [SEC-4]; recognition rather than recall [NNG-H6]
- **Fix:** Add a trailing chevron (› in --muted, 12 px) after 'Plan review, yesterday', or underline the title on hover and focus. Give the row a 1 px --border top divider, like the wave rows, so it reads as a list item.

## What works

- The owner's three notes are all handled. The miss is now an 'Outcome 1 miss' tab next to Tasks, with the done-when text and the miss list. 'planned' and 'done' are gone from the counts, which shortens the progress line at every width.
- The tabs keep the keyboard model at every width: one tab stop, Left and Right wrap, Home and End work, and Tab goes into the selected panel (the B430 row). Below 1180 px, Activity, Notes and Backlog still switch correctly after the class refactor (.body.side).
- Fixes from last round are in. In Running, the terminals readout agrees with the counts ('3 of 3 terminals in use', 3 working). The run facts can now be reached with the keyboard. #body has role=tabpanel and each tab has aria-controls.
- No contrast, clipping, overlap or reflow failures at any preset, at 200% text or in dark mode, including the warm '1 miss' and 'Not met' text.

## Not checked

- The real GPUI build, VoiceOver output and macOS full keyboard access. This is an HTML prototype, so R2 and R3 come from the markup, not from listening to VoiceOver.
- Opening a miss (B430) only shows a stub toast ('Opens B430'), so I couldn't walk where it leads.
- How the Outcome tab looks when the outcome is met, or when there are many misses. The prototype has one fixed miss and the status is always 'Not met'.
- Didn't load was not driven this round. I saw Loading only at macbook: its tab-strip block is one 180 px bar, which is close enough.
- Start/Pause, More, the breadcrumbs and the terminals popover were outside this round's scope and not re-walked.
- Round 2's R6 (about 300 px of empty background at 2560 with the panel open) is still there on purpose and not re-rated.
- Outside scope but noticed: the Outcome tab says 'Not met' and '1 miss' while the goal is still Planned, before it has started, which may confuse people. At 960 in Running there is no 'Made from' tab, while Planned at 1440 has one; this may be a data difference.
- Motion and reduced motion.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
