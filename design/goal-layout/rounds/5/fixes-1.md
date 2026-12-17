# Round 5 · fixes after review 1

All five findings were caused by this round; all fixed.

- R1 (Major): the missed state opens the first miss in the panel only where the panel docks (≥ 1180 px). Narrower, the page opens on the Outcome tab with the panel closed. When the panel covers the page, its hold box adds the Done when line.
- R2 (Minor): gone with R1; the state no longer opens a modal by itself.
- R3 (Minor): opening a task redraws the misses, so the old selection clears. The open miss gets a 3 px accent bar and aria-current.
- R4 (Minor): × reads "Close the issue (Esc)" when an issue is open; the divider is "Resize the side panel".
- R5 (Cosmetic): the ref pill is gone from the issue panel; the breadcrumb carries it.

Checked: 1440×900 (docked, B430 open, bar on the row) and 960×1080 (tab first, panel closed; clicking B436 opens the modal with Done when).
