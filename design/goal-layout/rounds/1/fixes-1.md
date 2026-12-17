# Round 1 fixes

- R1 (3): popover fits the window: max-height from the space under the line, opens above it when that's under 280 px, overscroll contained; the facts line scrolls into view first. Checked at 900×560 (288–548 of 560) and 1366×600.
- R2 (3): under 1180 px the task panel is modal: scrim, page inert, focus to its close button, back to the row on close; scrim click closes.
- R3 (2): run facts are a bordered pill set 16 px apart from "Est …", no separator before it.
- R4 (2): popover markup sits right after its button, so Tab past its last control goes on to the next page control.
- R5 (2): Try again moves focus to the loading block, then to the goal's name once loaded.
- R6 (1): the docked panel takes the width left past the content's 1466 px cap (480–720 px) until dragged.
- R7 (1): "0.4×" reads "0.4× the estimate".
