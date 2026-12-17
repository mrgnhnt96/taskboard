## Verdict

I reviewed the macOS Goal page as a canvas build, with real mouse, wheel and key input. Sizes checked: laptop-hd 1366×768, macbook 1440×900, desktop-qhd 2560×1440, snap-half 960×1080, min-window 900×560 and short 1366×600. I checked the Planned, Running, Loading and Didn't load states, light and dark, and 200% text at 960. macbook-15 and desktop-fhd I only reasoned about from the CSS breakpoints. Contrast and layout come from `inspect`, and the composition audit ran at 1440. The redesign does what the owner asked. The "How it runs" card is now one quiet, dot-separated facts line under the summary, with a chevron that opens a popover. The Notes and Backlog column only appears when it has content (Running, page width ≥1180). Blurred, the screen reads in order: title, facts, progress bar, then wave cards as the dominant mass. It looks organised, not cluttered. No text contrast fails in either scheme, and nothing is cut off or overlapping at 200% text without the popover. Counts: 0 Catastrophe, 2 Major, 3 Minor, 2 Cosmetic. The top problem was caused by this round. The new popover is placed below the facts line with a fixed max-height, so at the stated minimum (900×560) and short (1366×600) windows it runs 184–200 px past the bottom of the window. The device list and "Show all 35" are cut off and can't be scrolled to.

## Findings

### R1 · 3 Major · How it runs popover runs off the bottom of short windows (caused by this round)
- **Element:** Goal › facts line › How it runs popover (#howpop), at min-window 900×560 and short 1366×600, Running and Planned, light and dark
- **Evidence:** Confirmed
- **Problem:** The popover opens 264 px down the window with max-height min(520px, 100% − 64px), which ignores where it starts. At 900×560 it runs from y 264 to 760 in a 560 px window. At 1366×600 it ends at 784 in a 600 px window. Everything past the window edge, including most of the device list and the 'Show all 35' / 'Show fewer' link, can't be seen or scrolled to: after scrolling the popover to its end, the link sat at y 670 against a window bottom of 511. Wheeling past the popover's end also scrolls whatever is behind it.
- **Principle:** Overlays stay inside the window and their body still scrolls when the window shrinks (checklist pass 7, resize with an overlay open) [mobile:CSS-MINMAX] [WCAG-1.4.10]; overscroll on an overlay is contained [MDN-OVERSCROLL]; nothing reachable only off-screen [NNG-H6]
- **Fix:** In placePop, set maxHeight to the window height minus the popover top minus 12 px. When that leaves less than 280 px, open the popover above the facts line instead, or pin it to top 56 px (below the title strip) with max-height = window height − 68 px. Add overscroll-behavior: contain to .pop. Keep the 'Show all 35' link reachable inside the scrolling body, or put it in a footer that doesn't scroll.

### R2 · 3 Major · Keyboard focus lands on Pause and More while the overlay task panel hides them (already there)
- **Element:** Goal › header › Pause/Start, More ways to start, More (and the facts line) under the task panel, at min-window 900×560 and any page under 1180 px (overlay mode), Running
- **Evidence:** Confirmed
- **Problem:** Below 1180 px the task panel floats over the page, but the page behind still takes keyboard focus. Shift+Tab from the open row reaches Pause and More. At their centres, elementFromPoint returns the panel's title (#tp-title), so the focused control is fully hidden, and Enter or Space would pause the goal unseen. The panel isn't modal and has no scrim, so it isn't clear which surface has focus.
- **Principle:** Focus not obscured [WCAG-2.4.11]; focus order [WCAG-2.4.3]; visibility of system status [NNG-H1]
- **Fix:** In overlay mode (screen < 1180 px), choose one model. Either make the panel modal: set inert on .page, move focus into the panel when it opens, and return focus to the row when it closes. Or keep it non-modal but use scroll-padding-inline-end on .page so a focused control is scrolled clear of it. Better still: at that width, shrink the page and dock the panel at min(480px, 45%) instead of covering the header actions.

### R3 · 2 Minor · The run facts line doesn't look like a control and blends into the plain facts (caused by this round)
- **Element:** Goal › facts line (.facts / #run), all sizes, most visible in Running at 1366 and 960×1080 at 200% text
- **Evidence:** Confirmed
- **Problem:** In Running, the line reads 'Est 6h · Running 2h 10m · 0.4× · 2 terminals, 2 in use · In order, by wave · Stops after wave 2 · Close when done · Jira off · 35 devices ⌄'. That is nine facts in 12 px muted text, all joined by the same '·'. Only the last six are a button, and the only hints are a 10 px chevron at the far end and a hover fill. The owner-approved Jira On/Off toggle now sits two steps behind this unmarked control. At 200% text the button wraps to its own line and leaves a dangling '·' after '0.4×'.
- **Principle:** One look per role; nothing interactive that looks like a plain label [SEC-4]; controls look like what they are [WCAG-1.4.11] [NNG-H6]; grouped by space [SEC-2]
- **Fix:** Separate the two groups. Show 'Est 6h · Running 2h 10m · 0.4×' as plain text. Then, after a 16 px gap (not a '·'), show the run facts in a quiet pill with a resting 1 px var(--border-2) border, radius 6 px, height 24 px and padding 0 8px, chevron included. Drop the trailing separator span so a wrap never leaves a lone '·'. Optionally, start the pill with a 12 px gear or 'Runs:' label so it reads as settings.

### R4 · 2 Minor · Tab from the popover's last control leaves the page instead of going to the next control (caused by this round)
- **Element:** Goal › How it runs popover › last control ('Show all 35' / 'Show fewer'), 1440×900, light
- **Evidence:** Confirmed
- **Problem:** Tab from the last popover control closes the popover without stopping the default action. Because the popover sits at the end of the window's markup, focus jumps past the waves, Notes and the task panel and leaves the window altogether: in the canvas it landed on the dock's size button. A keyboard user loses their place. The next stop should be the control after 'How it runs' (Outcome not met, or the Wave 1 header).
- **Principle:** Focus order follows the reading order; closing a popover returns focus sensibly [WCAG-2.4.3] [desktop:APG-DIALOG]
- **Fix:** In the popover's Tab handler, also call preventDefault on a forward Tab from the last control, close the popover, and move focus to the next tabbable element after #run in the page. Or move the popover's markup to right after #run so the natural order already works.

### R5 · 2 Minor · Try again drops keyboard focus to the page body (already there)
- **Element:** Goal › Didn't load › Try again, 1440×900, light
- **Evidence:** Confirmed
- **Problem:** Clicking Try again switches the page to Loading, which hides the button, and focus falls to body. When the goal loads, a keyboard or VoiceOver user starts again from the top of the window and gets no announcement that it loaded.
- **Principle:** Focus order [WCAG-2.4.3]; status messages [WCAG-4.1.3]
- **Fix:** Before the state changes, move focus to the loading container (tabindex=-1, aria-busy). When the goal loads, move focus to the h1 (tabindex=-1). Or keep the button visible but disabled with 'Trying…' until the outcome is known.

### R6 · 1 Cosmetic · Wide band of empty space between the content and the task panel at 2560 (likely caused by this round)
- **Element:** Goal › page content, desktop-qhd 2560×1440, Running with the task panel open
- **Evidence:** Confirmed
- **Problem:** Content stops at max-width 1466 px and is left-aligned, and the task panel stays at 480 px. That leaves about 560 px of empty background between the Notes column and the panel, while the panel's own text wraps tightly. The work isn't using the room the window gives it.
- **Principle:** Large displays show more with less nesting [HIG-MACOS]; the work dominates [SCR-1]; the owner's note on side white space [LESSONS L3]
- **Fix:** Let the docked panel use the spare width: --tp-w = clamp(480px, 100vw − 1466px − 72px, 720px). Or centre .content inside .page with margin-inline: auto when the page is wider than its max-width.

### R7 · 1 Cosmetic · '0.4×' has no meaning without context (already there)
- **Element:** Goal › facts line › 'Running 2h 10m · 0.4×', Running state, all sizes
- **Evidence:** Confirmed
- **Problem:** A bare multiplier next to the estimate doesn't say what it measures (elapsed against estimate? pace?), and nothing on screen explains it.
- **Principle:** Match between the system and the real world [NNG-H2]
- **Fix:** Spell it out as '36% of estimate' (or whatever the ratio means), or keep '0.4×' and add a tooltip and accessible name such as '0.4× of the estimate used'.

## What works

- The round does what the owner asked: the How it runs card no longer takes a column. All its facts fit in one line under the summary, and the wave list gets the full width in Planned.
- The Notes/Backlog aside only appears when it has content, and it moves below the waves when the page is narrower than 1180 px, so the layout drops a column in a planned order.
- Jira Off shows in the warning colour in the facts line, so the one owner-approved setting is visible without opening the popover, and the toggle confirms with a toast.
- No text contrast fails in light or dark mode, and the page (popover closed) shows no clipping or overlap at 200% text at 960×1080. Row arrow keys, Shift+F10 and the context menu, and Esc closing popover then panel in order all work with real input.

## Not checked

- macbook-15 (1680×1050) and desktop-fhd (1920×1080) weren't driven one by one; I only reasoned about them from the 1180 and 1420 container breakpoints.
- Real GPUI rendering: this is an HTML prototype. Native popover placement, VoiceOver output, and macOS focus and full-keyboard-access behaviour can't be confirmed here.
- When the canvas is zoomed below 100%, the popover covers its own trigger. This comes from placePop using screen-px offsets inside a scaled frame. At 100% zoom it sits 6 px below the button correctly, so I treated it as a prototype artifact, not a finding.
- Toast announcements (canvas.toast is a stub), so I couldn't check status messages for the Jira toggle [WCAG-4.1.3].
- Start/Pause, More ways to start, More, the breadcrumbs, Outcome not met, Open in its own window and the panel tabs are stubs with no behaviour, so I couldn't walk their flows.
- The task panel divider's drag and keys weren't driven this round; it is outside this round's change.
- Motion and reduced motion, and the real data-load timing.
- Whether the overlay task panel below 1180 px existed before this round. I marked R2 'already there' on the assumption that the panel is existing app behaviour.
- Outside the round's change but noticed: in Planned, the progress line shows 'Outcome not met · 1 miss' in warning colour for a goal that hasn't started. That may confuse readers about what was missed.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
