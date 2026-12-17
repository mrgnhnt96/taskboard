## Verdict

Round 5 is a macOS Goal page, reviewed in the canvas build (an HTML stand-in for the GPUI app) with real mouse, wheel and keyboard input. I checked the new "Outcome missed" state at desktop-qhd 2560×1440, macbook 1440×900, laptop-hd 1366×768, snap-half 960×1080, short 1366×600 and min-window 900×560. At macbook I also checked dark mode, and at 900×560 dark mode and 200% text. I ran `inspect` at each size and found no contrast, clipping, overlap or target failures. The two small breadcrumb buttons pass WCAG 2.5.8 by spacing, as in round 4.

This round answers the owner's note. The band is gone. In the missed state the page opens on the Outcome tab, and a "Not met" line under it reads "Every task is done. The goal finishes once each miss below is settled." Both misses are listed, and B430 is already open in the right-hand issue panel with its four existing choices. Each choice has a one-line result next to it ("G66 stops waiting for it"). Start/Pause is removed, so only ••• is left in the header. Blurred at 1440 and above, the page reads in a calm order: title, full green bar "11 of 11", the red "Outcome 2 misses" tab, the miss list, then the panel. The one strong spot is the blue "Make it a task" button, which suits a panel where you act.

The design breaks below 1180 px, where the panel becomes a modal over the page. At snap-half and min-window the missed state opens straight into a modal about one issue, and keyboard focus is left on the page body. The panel skips the Done when line because "the Outcome tab beside it already shows it", but at these widths the Outcome tab is hidden behind the scrim.

Counts: 0 Catastrophe, 1 Major, 3 Minor, 1 Cosmetic, all caused by this round.

Top problem: R1, at narrow windows the missed state opens as a modal that hides the explanation this round moved off the band.

## Findings

### R1 · 3 Major · Below 1180 px the missed state opens straight into a modal issue panel that hides the outcome it should explain (caused by this round)
- **Element:** Goal › Outcome missed state on entry › issue panel (#tpanel as role=dialog) over the page; snap-half 960×1080 and min-window 900×560, light and dark, both at 100% and 200% text
- **Evidence:** Confirmed
- **Problem:** On entering the state, onState sets tab='outcome' and issue='B430' and opens the panel. Below 1180 px syncModal() makes the panel a modal: the page is inert and greyed by the scrim. So the first thing a person sees is one bug's detail and four action buttons. The 'Not met' line, Done when, the second miss and the '2 misses' count are all under the scrim, cut off at the panel edge. The panel leaves out Done when on purpose, because the Outcome tab is meant to be beside it. At these widths it isn't. All that's left of the old band's explanation is 'Holds G66 open, with 1 other miss.' At 900×560 and 200% text, the choices start below the fold of the modal. Docked at 1366 px and wider, the same opening works well.
- **Principle:** Visibility of system status [NNG-H1]; recognition rather than recall [NNG-H6]; less modality on desktop [HIG-MACOS]; frequent in view, rare behind [SEC-8]
- **Fix:** Auto-open the issue panel only when it docks (#win at 1180 px or wider). Below 1180, open on the Outcome tab with the panel closed, so the 'Not met' line and both misses show first. Then a click on a miss row opens the modal, and the person knows why it opened. Also add one line to the issue panel's .ip-hold box when it is modal: 'Done when: every open Quill and quill-tests backlog item… is fixed, or closed with a reason.' Show it only when syncModal() returns true, since the docked layout already shows it beside the panel.

### R2 · 2 Minor · When the missed state opens the modal itself, focus stays on the page body (caused by this round)
- **Element:** Goal › Outcome missed state on entry › issue panel; snap-half 960×1080 and min-window 900×560
- **Evidence:** Confirmed
- **Problem:** openIssue() and openTask() move focus to × when the panel is modal. The onState path opens the same modal but never moves focus: document.activeElement is BODY while the page is inert. A VoiceOver or keyboard user isn't told a dialog opened. Their first Tab lands on 'Open in its own window' with no context.
- **Principle:** Focus order: opening a dialog moves focus into it [WCAG-2.4.3] [desktop:APG-DIALOG]
- **Fix:** If R1's fix keeps the panel opening on entry, open it through openIssue('B430', null) instead of setting the class by hand, so the modal branch focuses #tp-close, or better the h2 #ip-title with tabindex=-1. With R1's fix as written, the panel doesn't open below 1180 and this goes away.

### R3 · 2 Minor · The selected miss is marked only by a faint tint that isn't exposed, and the tint stays after the panel switches to a task (caused by this round)
- **Element:** Goal › Outcome tab › Misses › B430 row (.misses button.sel); macbook 1440×900 light, and every docked size
- **Evidence:** Confirmed
- **Problem:** Steps, with real clicks: enter the missed state, click Tasks, click T1290, then click Outcome. The panel shows T1290, but B430 still has its selected tint, because openTask() doesn't call drawOutcome(). The page then says two different things are open. The tint itself is --accent-soft #e8eefd on --card #ffffff, about 1.1:1, which is hard to tell from the hover state. It has no aria-current or aria-pressed, so screen readers aren't told which miss is open.
- **Principle:** One fact, one place [SEC-7]; visibility of system status [NNG-H1]; use of colour [WCAG-1.4.1]; name, role, value [WCAG-4.1.2]
- **Fix:** Call drawOutcome() in openTask() (and drawWaves() in openIssue() already clears the task-row .sel). Give the selected miss a 3 px --accent bar on its leading edge (box-shadow: inset 3px 0 0 var(--accent)) as well as the tint, so the selection reaches at least 3:1. Add aria-current="true" to the selected row.

### R4 · 2 Minor · The issue panel's close button and divider are still named for a task (caused by this round)
- **Element:** Goal › issue panel header › × (#tp-close) and #divider; every size, Outcome missed and any state where a miss is opened
- **Evidence:** Confirmed
- **Problem:** With B430 open, the panel is labelled 'Issue'. Its close button is still announced as 'Close the task (Esc)', its tooltip says the same, and the divider is still 'Resize the task panel'. A VoiceOver user is told they're closing a task that isn't there.
- **Principle:** Headings and labels describe purpose [WCAG-2.4.6]; name, role, value [WCAG-4.1.2]; consistency [NNG-H4]
- **Fix:** In drawPanel(), set the close button's aria-label and title to 'Close the issue (Esc)' when issue is set and 'Close the task (Esc)' otherwise. Name the divider 'Resize the side panel' so it fits both.

### R5 · 1 Cosmetic · The issue ref is shown twice at the top of the panel (caused by this round)
- **Element:** Goal › issue panel › header breadcrumb 'G66 Quill backlog sweep › B430' and the pill row 'Backlog · Bug · B430'; every size
- **Evidence:** Confirmed
- **Problem:** B430 shows in the breadcrumb and again as a grey pill 16 px below it, in the first two lines of a short panel. LESSONS L7 asks not to repeat what the breadcrumbs already say.
- **Principle:** One fact, one place [SEC-7]; don't repeat the breadcrumbs (LESSONS L7); aesthetic and minimalist design [NNG-H8]
- **Fix:** Drop the mono B430 pill from .ip-pills, leaving 'Backlog · Bug'. The breadcrumb already carries the ref.

## What works

- It answers the owner's note: no band and no 'See the misses' button. Every task done shows as a full green bar, '11 of 11' and all three waves Done. One plain line under 'Not met' says what's left. The four choices sit next to the miss, with no extra step.
- Each choice says what happens to G66 ('G66 stays open until the task is done', 'G66 stops waiting for it'), so the difference between Won't do and Finish without it can be read rather than guessed. The hold line counts the other misses correctly ('with 1 other miss').
- Start/Pause and the review-stop flag are removed when nothing is left to run. The Outcome tab counts '2 misses', and B436 traces back to T1293 in Activity.
- Keyboard and focus work in the docked layout: opening a miss keeps focus on its row, and Esc or × returns focus to the miss that opened the panel (round 4's R1 doesn't come back here). In the modal layout, Tab stays inside the panel and the panel body scrolls under the wheel and Tab at 200% text. No contrast or clipping failures in light or dark.

## Not checked

- What happens after a choice. Each button only shows a stub toast ('Closed it: B436'), so I couldn't see whether the miss leaves the list, whether the count drops, the 'Last thing holding G66 open.' wording, or how the goal finishes after the last miss.
- Whether a choice should ask to confirm or offer Undo. Won't do closes an issue in one click next to the primary button. The brief says these are existing, owner-approved actions, so I didn't rate it.
- How the Outcome tab looks when the outcome is met, or with many misses. The prototype has two fixed misses.
- Loading and Didn't load weren't re-driven. The round doesn't change them.
- Every layout I didn't measure was left out: desktop-fhd and macbook-15 weren't run individually. They sit between macbook and desktop-qhd, which both pass.
- The real GPUI build, VoiceOver output, macOS full keyboard access, and whether the toast is announced.
- Already reported and not re-rated: round 2's R6, the empty background of about 300 px at 2560 with the panel open, which is still visible in the missed state at desktop-qhd.
- Outside scope, but noticed: in Activity, 'found a miss on the done-when: B436' shows B436 as plain text, not a link to the miss.
- Motion and reduced motion.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
