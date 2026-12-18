## Verdict

Both requests are met, and nothing here blocks the round. Hovering a goal opens a readable summary card beside the panel, and a quiet hairline now separates "In progress" from "Waiting on you".

I reviewed the macOS canvas build with real pointer, wheel and key input. I opened the card at all six presets plus 900×560 and 1366×600. I ran the layout and contrast measurements at 1440×900 dark, 900×560 in both schemes, 900×560 light at 200% text, and 1680×1050 light. No text contrast failures turned up there.

First impression, from ordinary screenshots: the list still reads as organised. The waiting goals come first, the divider makes the second group clear, and the card doesn't cover any rows.

Counts: 0 catastrophes, 0 major, 3 minor, 2 cosmetic. The top problem is R1: the card vanishes when you move the pointer towards it. R2 is the most useful wording fix, because it affects G64, the row the owner pinned. R5 from the last round is still open and appears here as R3.

## Findings

### R1 · 2 Minor · The card disappears when you move the pointer onto it
- **Element:** Both screens › Active goals › goal hover card. Tested on G66 at 1366×768, dark; the same code serves every row.
- **Evidence:** Confirmed
- **Problem:** Already there from last round's side placement, but it matters more now that the card holds a question and status to read. Moving from the row towards the card closes it. With the pointer resting where the card was, the panel edge's "Drag to resize · double-click to reset" tooltip was showing instead. Someone using screen zoom, or who simply follows the card with the pointer, loses the text while reading.
- **Principle:** Content shown on hover must stay open while the pointer moves over it [WCAG-1.4.13]
- **Fix:** Let the card receive the pointer, and keep it open while the pointer is over the row, the 8px gap or the card. Give it a grace period of about 300 ms before closing, and hold back the panel edge's tooltip during that time. Keep the instant switch when the pointer moves to another row.

### R2 · 2 Minor · A stuck goal's card doesn't say what the task is
- **Element:** Goal › Active goals › hover card for stuck goals: G64 and G43, at 1440×900 dark and 900×560 light. G225 uses the same wording in code.
- **Evidence:** Confirmed
- **Problem:** Caused by this round. G64 reads "No update for 3d · Larger album art in split view". Other cards introduce the text with "Asks you", "In review" or "Working on". Here nothing says whether the album art task is the one that stalled, the next one or the last one finished. The bold part also repeats the row's "Stuck 3d" in different words, so the most prominent line adds little.
- **Principle:** Plain, natural wording [NNG-H2]; the same thing keeps the same name [NNG-H4]; one fact, one place [SEC-7]
- **Fix:** Use "Stuck on · Larger album art in split view", keeping the warm colour on "Stuck on". Move the age to the footer where every other card has it: "roon · updated 3d ago".

### R3 · 2 Minor · Goal names are still cut at the default panel width
- **Element:** Both screens › Active goals › row names. Measured at 900×560 (280px panel), 1440×900 (320px panel), and 900×560 at 200% text.
- **Evidence:** Confirmed
- **Problem:** Already there; this is R5 from the last round. At 280px all 12 names are cut, by 13 to 128px. At 320px six of the 12 are cut. At 200% text, names now take two lines, but 10 of 12 still lose their end. The new card shows the full name after 300 ms, which helps with one goal at a time but not when scanning the list.
- **Principle:** Recognition rather than recall [NNG-H6]; text stays usable at 200% [WCAG-1.4.4]
- **Fix:** Make 320px the default below 1280px as well. On this data six more names would fit, and the page would keep 580px at the 900px minimum. At enlarged text, allow three lines instead of two. If the owner prefers 280px, record that decision and close this finding.

### R4 · 1 Cosmetic · Some cards say "In review" or "working" twice
- **Element:** Both screens › Active goals › hover cards for G66, G58, G40 and G222
- **Evidence:** Confirmed
- **Problem:** Caused by this round. G66 says "In review · One helper for rotating a device", then "10 of 15 · 1 in review" two lines below. G222 says "Working on", then "1 working". The second mention adds nothing when there is only one such task.
- **Principle:** One fact, one place [SEC-7]; drop counts the reader can infer (LESSONS L9)
- **Fix:** Leave the count out when the status line already names the only task in that state: "10 of 15" for G66 and "99 of 100" for G222. Keep it when it adds something, such as "6 of 21 · 5 working" on G63.

### R5 · 1 Cosmetic · The card shows one question and can't say there are more
- **Element:** Needs you › Active goals › hover cards for waiting goals, such as G63 and G67, at 1680×1050 light
- **Evidence:** Likely
- **Problem:** Caused by this round. The badge counts 8 tasks that need the owner, but only 6 goals are listed as waiting, so some goals probably have more than one question. The card shows one with no sign of others. The sample text shows the effect: G63's card asks about AirPlay shipping first, while the Needs you page shows G63 asking whether Cast keeps playing when the phone locks. That page is placeholder content, so treat the mismatch as a question for the real data.
- **Principle:** Visibility of system status [NNG-H1]; one fact, one place [SEC-7]
- **Fix:** Show the goal's newest open question, worded exactly as on the Needs you page. When there are more, add the number to the status line, for example "Asks you · Should Cast keep playing when the phone locks? · 1 more". Use the same sample question in both places.

## What works

- The card answers the request in a sensible order: full name, what is happening now, progress, then project and age. It opens beside the panel, level with the row where there is room, so it never hides the list.
- Timing feels right. The first card opens after 300 ms, moving to the next row swaps it in about 25 ms, and moving within a row doesn't make it flicker.
- The card stays inside the window in every case tested, including the last row at 900×560 and the longest card at 200% text. Last round's clipping problem is fixed.
- The divider is slight, as asked. It lines up with the row text, shows in both schemes and under a project filter, and scrolls away when the heading sticks.
- The card also opens on keyboard focus and follows the arrow keys. Right-clicking closes it so it doesn't compete with the menu, and each row's accessible name now includes the same question or task.

## Not checked

- Screen reader output, and the native Rust app: only the HTML canvas was driven.
- Closing a hovered card with Esc when nothing in the app has focus. It stayed open in the canvas in that case, but closed when a field or row had focus. The canvas's own focus handling may be the cause, so check it in the native app.
- The formal composition audit and its blurred screenshot were not run. Composition was judged from ordinary screenshots.
- Contrast and layout measurements at 1366×768, 1366×600, 1920×1080, 2560×1440 and 960×1080. The card was opened and its position checked there, but I didn't review measurements. The "Failed" card's red text was only seen, not measured.
- Both schemes at every size, and 200% text anywhere except 900×560 in light.
- The "All clear" state was loaded but not assessed. It has no goals, so neither the card nor the divider applies.
- Panel widths set by dragging (240 to 420px), very long questions, and a list with only one of the two groups.
- Loading and offline versions of the card: the design has none.
- Touch input, real display scaling and motion.
- The right-hand page column, which the brief says is placeholder. It was used only as a comparison in R5.
- The search field was flagged by the edge check, but that measures the bare input inside its bordered box, so it is not a finding.
- No separate problems outside the scope were noticed. One reviewer finds only some of the problems, so a second reviewer or a short usability test with the owner would find more.
