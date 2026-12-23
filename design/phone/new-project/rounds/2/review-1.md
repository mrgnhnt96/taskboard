## Verdict

The round does what the note asked. On all four kinds, the ruled-line inputs are now one calm white card, with small labels inside and Details filling down to the buttons.

I reviewed it as an iPhone touch design (compact width in portrait, compact height in landscape), using the working canvas with real taps, clicks and keys, plus its code. Sizes: 320×568, 375×667, 393×852 and 430×932 in portrait, and 568×320, 667×375 and 852×393 in landscape. I also checked 200% text on New task and dark mode at 430×932.

Blurred, the screen reads as organised: a quiet page, one large writing area and one blue button. The card's own edge almost disappears.

Counts: 0 catastrophes, 2 major, 3 minor, 1 cosmetic. The top problem was already there but matters more now that Details is the main writing area: a long entry runs behind the buttons and keyboard, so you can't see what you're typing (R1). The most important problem linked to this round is that a tap meant for Details can put the cursor in Title (R2).

## Findings

### R1 · 3 Major · Long text in Details runs behind the buttons and keyboard (already there)
- **Element:** New task › words card › Details, keyboard up, at 393×852 and 375×667 portrait
- **Evidence:** Confirmed
- **Problem:** Already there. The page doesn't scroll to follow the cursor as you type. At 393×852, after typing 14 lines, lines 11 to 14 and the cursor were hidden behind the action bar and keyboard. At 375×667, everything from line 12 was hidden. The scroll-into-view code (reveal) runs only when a field gets focus or the window resizes, never on input. This round makes Details the large writing area, so more people will reach this point.
- **Principle:** The place you're typing stays visible with the keyboard up [mobile:HIG-KEYBOARD]; visibility of system status [NNG-H1]
- **Fix:** On every input and cursor move in a field, find the cursor's line and scroll the page until that line sits at least 12 px above the top of the action bar. Do the same while dictated words arrive. Alternatively, cap Details at the visible space while the keyboard is up and let it scroll inside.

### R2 · 3 Major · Tapping Details can put the cursor in Title (caused by this round: new card padding, older tap handler)
- **Element:** New task › words card › Details, at 852×393 landscape (tap in the lower part, about 45 px above the card's bottom edge); also a mouse click on Details' left padding at 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round in effect: the handler is older, but the new card's padding now looks like part of Details. In landscape, a tap low in Details raised the keyboard, the layout moved mid-tap, and focus ended in Title. This happened on repeated tries. Taps near the middle of Details at the same size stayed correct, as did the portrait taps I tried and those at 667×375. When it goes wrong, people type their details into the title. The cause is a click handler that sends any click in the writing area outside a text box to Title.
- **Principle:** Error prevention [NNG-H5]; focus goes where the user pointed [WCAG-3.2.1]; the whole visible target works [NNG-FITTS]
- **Fix:** In the writing-area click handler, focus the text box of the section that was pressed (closest('.wfield')), and fall back to Title only for a press outside both sections. Decide the target at pointerdown, and do nothing if a text box already took focus during the same tap. Move the card's padding onto the text boxes so each section is all one target.

### R3 · 2 Minor · The active or listening field is marked mostly by label colour (caused by this round)
- **Element:** New task, goal, idea and backlog item › words card, focused and while dictating; the broken ring shows at 375×667 and 320×568 with the keyboard up
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The 2 px blue ring goes round the whole card, so it doesn't say whether Title or Details is active. Only the label changes, from grey #5f6b7a to blue #2c55d4, and those two differ by just 1.15:1 in brightness. When typing, the cursor helps. While dictating there is no cursor, so colour alone shows which field your words go into, and the ring looks the same as ordinary focus. On small phones the card is taller than the visible space, so the ring shows as two loose vertical blue lines cut off by the bars.
- **Principle:** Colour isn't the only signal [WCAG-1.4.1]; visibility of system status [NNG-H1]; THEME.md bans state shown by colour alone
- **Fix:** Mark the active section, not the card. Keep the card's edge still and put a 3 px focus-ring-blue bar down the leading edge of the active section only. While dictating, also add a small microphone icon and the word "Listening" beside that section's label.

### R4 · 2 Minor · The card's edge barely shows, and the project button looks like another field (caused by this round)
- **Element:** All four new-item screens › words card and project line, light and dark, at every size
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The card is white on #f6f7f9 (1.07:1) with a #e2e6eb edge (1.17:1 against the page). Dark mode's edge is 1.41:1. An empty field has no placeholder, so that edge is what shows where to write, and it is hard to see in bright light or with low vision. The old underline was about 3.3:1. The project line also changed from a grey fill to the same white fill, edge and corners as the card, so a button and a writing area now look alike.
- **Principle:** Control boundaries need 3:1 [WCAG-1.4.11]; one look per role [SEC-4]
- **Fix:** Keep the card and change only its outer 1 px edge to --color-outline: #7f8896 in light (3.34:1 on the page, 3.58:1 on the card) and #6f7a88 in dark (4.31:1 and 3.80:1). Leave the inner divider light so it doesn't read as a ruled line. Put the project line back to its grey fill (--color-surface-sunken, #e9ecf0 in light) with no edge.

### R5 · 2 Minor · "Give it a title first." appears under Details, not Title (already there)
- **Element:** New task › words card › error after saving with no title, at 393×852 and 375×667
- **Evidence:** Confirmed
- **Problem:** Already there, but the card makes it worse. The message sits below the whole card, about 270 px under the Title field at 393×852 and about 157 px under it at 375×667. It now reads as an error about Details. Title itself has no error mark; it only shows the normal blue focus label.
- **Principle:** Errors identify the field and sit next to it [WCAG-3.3.1] [NNG-H9]
- **Fix:** Move the message inside the Title section, directly under its text box and above the divider, with the error colour and an icon. Set aria-invalid on the title box and link the message with aria-describedby. Clear it on the first character typed.

### R6 · 1 Cosmetic · In landscape, the project line stops 8 px short of the card below it (caused by this round)
- **Element:** All four new-item screens › project line, landscape, at 852×393 and 667×375, keyboard down
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The project line's right edge is 8 px inside the words card's right edge, because an empty column for the Start now button still takes its gap. It shows now that both are white cards with the same edge, one directly above the other.
- **Principle:** Sections share edges [SCR-4]
- **Fix:** Drop the empty last column and its 8 px gap from the landscape top bar when it holds no button, so both right edges line up.

## What works

- One card with labels inside replaces the ruled lines on New task, goal, idea and backlog item, which answers the note and matches the owner's lesson.
- Details fills the space down to the buttons, so the writing area is clearly the biggest thing on the screen.
- No text contrast failures in light, dark or 200% text at the sizes measured, and Start now stays on screen at 200% text in portrait with the keyboard up.
- In landscape the card splits into Title and Details side by side, and keyboard focus follows the visual order.

## Not checked

- A real iPhone: the real iOS keyboard, rotation, Face ID, haptics, motion and the real microphone. The canvas simulates these. R2 depends on the layout moving when the keyboard opens, so confirm it on a device.
- VoiceOver output, including whether the error and dictation status are announced.
- Dark mode in landscape, and on New goal, idea and backlog item. The round's colours are shared, but I measured dark only at 430×932.
- 200% text on New goal, idea and backlog item.
- Every saved data state on the new card: I tried default, long, Mac down, failed and empty title. Offline was captured but not examined; loading, one Mac and a saved draft were not tried.
- Goals and Plan were not reviewed again, because they are approved earlier designs.
- Round 1 was not run side by side. "Already there" and "caused by this round" come from the diff, the code and round 1's screenshots.
- Safari: everything ran in Chrome.
- One reviewer finds only some of the problems. A second reviewer or a usability test will find more [NNG-HE].
