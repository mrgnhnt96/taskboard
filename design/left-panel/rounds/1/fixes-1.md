# Round 1: what changed after the review

| # | Finding | Fix | Checked |
|---|---|---|---|
| R1 | Fixed 280 px panel cuts goal names | Panel follows the window: 280 below 1280, 320 from 1280, 360 from 1680; drag the edge (240–420 px, remembered, double-click or Enter resets; arrow keys, Home/End by keyboard) | 1440, 2560, 900×560 shots; arrow keys move it 320 → 360 |
| R2 | Problem footer hides usage words first | Extra problems are a "+2" badge; the health text ellipsizes; usage words never fold | 900×560 problem shot |
| R3 | Selected row fill nearly invisible | Current row: card fill, 1 px border-2 outline, 3 px accent leading bar | Goal screen shot |
| R4 | Bare counts in the page strip | Strip is icons only; only Days keeps a count, as an orange badge; counts stay in the opened list | Shots |
| R5 | Three counts for one fact | Goals dot and group counts gone; Needs you reads "8 tasks" in tooltip and name | Inspect |
| R6 | 200% text | Width is max(px, 17.5rem) capped at 40% of the window; page icons in em | 200% shot |
| R7 | Search field edge under 3:1 | Field border is a proposed --field-edge token (#7a8593 / #6f7a88, 3.2:1 and 3.9:1). The inspector still flags the borderless input inside the box: false positive | Computed |
| R8 | Focus lost after navigating | The same goal or Needs you row takes focus in the new screen | Enter on G341 → focus on G341 in Goal |
| R9 | All clear says nothing to do | "No active goals · 3 up next ›" opens Goals | Clear shot |

Accepted: goal names stay one line (no 2-line clamp), so more goals fit, which is Morgan's first priority.
