review: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/rounds/3/review-1.md · opus · 36 turns · 159s · $1.37, first turn 0 cached / 32014 written · peak 125676
half (720×900) and the 720×480 minimum, in light and dark, at 100% and 200% text. I also set the Releases overview and the one-channel line pages so their content box measured 759 and 761 px. The rename holds up: inspect found no clipping, contrast failures or lost controls on any surface that shows a nightly name: line columns, the Nightly-only channel list, Your work, the task panel, the build pages, Find and the Releases overview. "Go to nightly 20261203.1" opens that build and moves focus to its heading. Nightly names wrap cleanly onto two lines at 200% text in narrow columns. The two wrapper changes look as intended: the overview switches from table to list exactly at 760 with the same content, and the one-channel month groups look the same as before. Counts: 0 Catastrophe, 0 Major, 1 Minor, 1 Cosmetic. The top problem is that the failed nightly's error still says its changes "went into run 1234", right above a button that now says "Go to nightly 20261203.1". The page names the same build two ways.

## Findings

### R40 · 2 Minor · Failed nightly's message names the next build by its old run number
- **Element:** Build · failed nightly › error message and button row ("…Its 4 changes went into run 1234." next to "Go to nightly 20261203.1"). Seen at laptop-125, mac-half and 720×480, both schemes, 100% and 200% text
- **Evidence:** Confirmed
- **Problem:** The sentence says the changes went into "run 1234", and the button below it says "Go to nightly 20261203.1". Nothing on this page links the two: the facts panel only shows this build's own run (#1229). People can't tell whether the button takes them to the build the message means. The run number only appears next to the new name on the Nightly-only list.
- **Principle:** Consistency: one build, one name [NNG-H4]; one fact, one place [SEC-7]; match the user's words [NNG-H2]
- **Fix:** In 8-lines.js, change B['n-1229'].failed to "The build step failed: a signing profile expired. Its 4 changes went into nightly 20261203.1." Better still, build the sentence from B['n-1234'].name so the message and the button can't drift apart again. Keep "Open run 1229" and the CI run fact as they are: those are CI facts and correctly use the run number.

### R41 · 1 Cosmetic · Channel name and nightly name stutter in Furthest and the panel's Builds list
- **Element:** Your work · mobile › task rows' meta ("Furthest: Nightly beta nightly 20261203.1") and Your work · task panel › Builds ("Nightly beta · nightly 20261201.1"; the cell's accessible name is "Nightly beta: nightly 20261201.1"). Seen at laptop-125 and mac-half, both schemes
- **Evidence:** Confirmed
- **Problem:** Every nightly name starts with "nightly", so wherever it follows the channel name it reads "Nightly beta nightly 2026…". That stutter is most noticeable in the bold Furthest phrase, which has no separator. The old "nightly run 1234" had the same pattern, so this may predate this round. The new name makes it stand out more because the rest of the name is a bare number.
- **Principle:** Aesthetic and minimalist design: every word earns its place [NNG-H8]
- **Fix:** Where the channel already labels the value (Furthest, panel Builds rows, Your work cells), show the bare build ID ("Nightly beta 20261203.1"), or put a separator between them: "Furthest: Nightly beta · nightly 20261203.1". Keep the full "nightly 20261203.1" as the title on the build page and the line rows.

## What works

- All 11 screens use the new nightly name consistently, and the accessible names match it ("mobile, Nightly beta: nightly 20261203.1", "More for nightly 20261202.1"). Inspect found no cut or overlapping nightly text at any size, scheme or text scale I checked.
- At 200% text in narrow columns, the name wraps between "nightly" and the date, and the date stays whole. The build page heading at mac-half wraps the same way.
- Showing the CI run number in the Nightly-only list meta ("run 1234") next to the new name keeps the link to CI for people who know builds by run number.
- The overview's new wrapper and the one-channel month wrapper change nothing visible. At 759 the list shows and at 761 the table shows, with the same content and spacing, and the month groups look the same.

## Not checked

- Find matching: the search overlay returns canned results ("20261203" still lists the 1.88 builds), so I couldn't check whether searching the new name, part of the date, or the old run number finds a nightly. The prototype stubs the search.
- Earlier rounds' finding lists weren't provided, so I can't rule out that R41 repeats an earlier finding about the "Nightly beta nightly…" stutter.
- Presets other than laptop-125, mac-half and 720×480 (laptop-hd, macbook, desktop-fhd, desktop-qhd, snap-half, browser) were not re-checked this round, beyond the 863/865-wide frames I used for the 760 boundary.
- Loading, empty and down states were not re-walked; the nightly rename doesn't touch them, except the empty state's "first nightly runs…" copy, which is unchanged.
- Comparison with the previous round's rendering: I had no build of round 2 to compare against, so "looks as before" at 760 is judged against the CSS (the lp container and .ov/.ov-list rules are unchanged) and the screenshots.
- The task panel overlaying the main column at mac-half (inspect lists main text covered by it) is the existing shell's behaviour, so I didn't review it.
- Screen reader output, real macOS window behaviour, and motion.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
