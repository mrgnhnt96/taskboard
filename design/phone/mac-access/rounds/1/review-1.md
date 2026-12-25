## Verdict

Platform: iOS, compact width, touch. Evidence: the local canvas build, driven with real mouse, wheel and key input, measured with inspect, plus the code. Most checks ran at 393×852. Selected screens were also checked at 375×667 (including 200% text), 320×568, 430×932 in dark mode, and 852×393.

The round does what was asked. "Hours, usage and alerts" now opens exactly those three things, and each Mac opens on its own page straight from the Macs sheet. First impression: the screens are quiet and organised, with no cluttered surface. The blurred One Mac page shows its name first, then Connection, then Disconnect.

There are 11 findings: no catastrophes, no major problems, 6 minor and 5 cosmetic. The top problem is R1. The new way in to a Mac is a small ⓘ with no word beside it, at the end of a row that does something else (filters Goals), under a title that only mentions filtering. People who tap the Mac itself, the obvious move, change the filter instead.

## Findings

### R1 · 2 Minor · The way in to a Mac is an unlabelled ⓘ on a row that filters
- **Element:** Macs sheet › Mac rows › ⓘ button, with two or more Macs, all sizes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Tapping a Mac's name filters Goals and closes the sheet; only the ⓘ opens the Mac. The title "Show work from" speaks only of filtering, so nothing visible says a Mac can be opened, renamed or disconnected here. With one Mac, the same row opens the Mac instead, so the behaviour changes when a second Mac is connected. The ⓘ is a known iOS pattern and has a 48px target and a good spoken name ("Open Work"), and a wrong tap is easy to undo. That keeps this minor, but it is the job this round was for.
- **Principle:** Users should notice the right action and link it to their goal [NNG-CW]; recognition rather than recall [NNG-H6]; same thing, same behaviour [NNG-H4]
- **Fix:** Replace the ⓘ with a visible word button, "Open", in the accent colour, at least 44 × 44 pt, matching its spoken name. Change the sheet title from "Show work from" to "Macs" so it covers both filtering and opening. Keep the row tap as the filter, with the tick showing the choice.

### R2 · 2 Minor · With several Macs, Hours, usage and alerts becomes a long page that repeats every Mac three times
- **Element:** Hours, usage and alerts › whole page, Five Macs state, 393 × 852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Every Mac appears under Work hours, again under Claude usage and again under Alerts. With five Macs, Work hours fills the first screen, the page scrolls about 1,080px and Alerts is last. Nothing at the top shows that usage or alerts exist below, and a Mac at 86% of its limit is off screen on arrival. With one or two Macs the page is fine.
- **Principle:** Few groups, frequent things in view [SEC-3] [SEC-8]; visibility of status [NNG-H1]
- **Fix:** Keep the three sections, but shorten Work hours. When every Mac has the same schedule, show "8:00 AM to 5:00 PM, weekdays" once under the heading and drop that line from each row. Put the finishing count on the same line as the status when it fits. From three Macs up, add a three-part control under the title (Hours, Usage, Alerts) that jumps to each section.

### R3 · 2 Minor · One Mac and its hours, usage and alerts don't link to each other
- **Element:** One Mac › whole page; Hours, usage and alerts › Mac rows; Back on both pages
- **Evidence:** Confirmed
- **Problem:** Caused by this round. One Mac shows only its name, connection and Disconnect, and says nothing about its hours, usage or alerts. The Mac rows on the Hours page don't open the Mac either. Back returns to Goals, not the sheet, so moving between the two takes Back, the Macs button and another choice. A Goals filter on one Mac is also ignored on the Hours page, which still lists them all.
- **Principle:** User control and freedom [NNG-H3]; flexibility and efficiency [NNG-H7]
- **Fix:** On One Mac, add one row between Connection and Disconnect: "Hours, usage and alerts" with a chevron, opening that page scrolled to this Mac. Back from there should return to the Mac. Leave the Hours page unfiltered, as its button promises, and don't make its rows open the Mac, since they already hold other actions.

### R4 · 2 Minor · Two Macs can be saved with the same nickname
- **Element:** Name and picture › Nickname field › Save
- **Evidence:** Confirmed
- **Problem:** Probably already there: the form seems to come from an earlier design. Naming the second Mac "Work" shows a grey note, but Save still goes through. The sheet, the Goals rows and the Hours page then show two Macs called Work, told apart only by their pictures. Someone could stop or disconnect the wrong one.
- **Principle:** Error prevention [NNG-H5]
- **Fix:** Either block Save while the name is taken, with the message by the field "Another Mac is called Work. Pick a different name.", or allow it and add the Mac's own name wherever the two appear, as in "Work (Mac Studio)".

### R5 · 2 Minor · The sheet's usage warning covers only one Mac and one of the two limits
- **Element:** Macs sheet › Hours, usage and alerts row › warning
- **Evidence:** Confirmed
- **Problem:** Read in the code, not seen as a drawn state; I can't tell whether it predates this round. The warning looks only at the 5-hour limit and names only the first Mac at 80% or more. A Mac close to its weekly limit, or a second Mac close to its 5-hour limit, raises nothing, so a quiet row can wrongly look like all is well.
- **Principle:** Visibility of system status [NNG-H1]
- **Fix:** Check both limits on every Mac at the same 80% threshold. For one, name the Mac and the limit: "Build Mac, 86% of 5 hours". For more, give a count: "2 Macs near a limit".

### R6 · 2 Minor · The edit page loses its title at 200% text
- **Element:** Name and picture › top bar › title, 375 × 667 at 200% text
- **Evidence:** Confirmed
- **Problem:** Probably already there. "Name and picture" is visible at normal size but disappears at 200%: the bar shows only Cancel and Save. Measured, the title is clipped and sits behind the page content. People using large text lose the only words that say what the page is for.
- **Principle:** Text resizes to 200% without losing content [WCAG-1.4.4]; Dynamic Type [mobile:HIG-TYPE]
- **Fix:** When Cancel, the title and Save don't fit on one line, move the title to its own line below the bar, left-aligned at 16px and allowed to wrap, as the Hours page does with its large title.

### R7 · 1 Cosmetic · "Work tonight" splits a Mac's facts at large text
- **Element:** Hours, usage and alerts › Work hours rows, 375 × 667 at 200% text
- **Evidence:** Confirmed
- **Problem:** Caused by this round. When the row wraps, the button lands between "Closed until 8:00 AM" and "3 goals are finishing", so the status reads as two separate pieces.
- **Principle:** Members of a group stay together [SEC-2]
- **Fix:** When the button wraps, place it after the last fact line ("8:00 AM to 5:00 PM, weekdays"), left-aligned with the text.

### R8 · 1 Cosmetic · The sheet's two lists start on different edges
- **Element:** Macs sheet › Mac rows and the two rows under the rule; All Macs tick
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Mac names start about 16px further right than "Hours, usage and alerts" and "Connect a Mac". The All Macs tick also sits in its own column with empty space to its right, so it looks out of place.
- **Principle:** Rows share edges [SCR-4]
- **Fix:** Give the lower rows' icons the same 40px column as the Mac pictures so all text starts on one edge. Let the All Macs tick sit at the right margin, as that row has no second button.

### R9 · 1 Cosmetic · The Search button covers controls until you scroll
- **Element:** Hours, usage and alerts › bottom right, 393 × 852, One Mac and Notifications off states
- **Evidence:** Confirmed
- **Problem:** The Search button was already there; the page beneath it is new this round. On arrival it lies over the "A goal finished" switch (one Mac) and "Open Settings" (notifications off), so a tap opens Search instead. At the end of the scroll everything clears it.
- **Principle:** Controls stay clear of overlays [NNG-FITTS]
- **Fix:** Shorten the page as in R2. In the Notifications off state, move that notice to the top of the page, above Work hours, so "Open Settings" is in view and clear of Search. Keep the space at the end of the page.

### R10 · 1 Cosmetic · Arrow keys don't move through the list of Macs
- **Element:** Macs sheet › radio list, with a hardware keyboard
- **Evidence:** Confirmed
- **Problem:** Read in the code; I can't tell whether it predates this round. The rows are announced as radio buttons but each is its own Tab stop with no arrow-key movement, and the ⓘ buttons sit inside the same group. Everything still works with Tab.
- **Principle:** A radio group is one Tab stop with arrows inside [MS-KBD]
- **Fix:** Make the ticked row the only radio Tab stop, let Up and Down move between rows without choosing, and choose with Space or Enter. Keep each Mac's open button as its own Tab stop.

### R11 · 1 Cosmetic · The disconnect question offers "Close" instead of "Cancel"
- **Element:** One Mac › Disconnect sheet › top-right button
- **Evidence:** Confirmed
- **Problem:** Probably already there. "Close" doesn't say whether the Mac stays connected. The edit page uses Cancel for the same meaning.
- **Principle:** Consistency and standards [NNG-H4]
- **Fix:** Label it "Cancel" on this sheet. Keep "Close" on sheets that ask nothing.

## What works

- The button now matches its page: "Hours, usage and alerts" opens those three sections and nothing else, and Macs have their own way in from the same sheet.
- Loading, unreachable, notifications off, one Mac and five Macs are all designed. An unreachable Mac says when it last updated and what may be wrong.
- Typed text is protected: Cancel asks "Discard changes?", and Esc on that question keeps the draft.
- Contrast had no failures in the light and dark checks. Esc closes the sheet and returns focus to the button that opened it. Changes such as "Working until 10:30 PM" show in the row straight away.

## Not checked

- VoiceOver output, real devices, haptics and motion.
- The on-screen keyboard over the Nickname field; the canvas doesn't have one.
- Prototype stubs: Search, Set up, Try again, Open Settings, the code scanner and the photo picker.
- The canvas's own small and large presets. I resized the medium one, so the other phones' real top insets weren't tested.
- Landscape in full: only the sheet was looked at, where "Connect a Mac" starts below the fold, and the side insets weren't drawn.
- Touch taps and swipes; the clicks and scrolling used mouse and wheel input.
- The composition audit ran only on One Mac with one Mac connected. The other screens were judged by eye and measurement.
- The Goals rows, which are a stand-in, were not judged as a design.
- Record to update, not a design fault: the "Macs sheet" decision in THEME.md still says this button opens the Macs page, which this design replaces.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more.
