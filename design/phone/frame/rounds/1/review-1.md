## Verdict

iOS phone app, round 1, reviewed on the local canvas build with real clicks, taps, keys and swipes, plus the source. Sizes covered: 320×568, 375×667, 393×852, 667×375 and 852×393, with light, dark and 200% text on the main screens.

First impression: organised. The lead question dominates Needs me, the groups below read clearly, and the thread and tinted header give it its own look. The away and Tailscale flow meets the brief. Contrast, text growth and target sizes held up in every inspection run.

The problems are in what happens after an action. There are 13 findings: 1 catastrophe, 5 major, 5 minor and 2 cosmetic. All were caused by this round, since nothing was carried over.

The most important is R1. After a failed "Send back", the button offered as "Try again" approves the design instead and throws the note away.

## Findings

### R1 · 4 Catastrophe · "Try again" does the opposite of what failed
- **Element:** Design to approve › pinned actions, state "An action failed", 393×852. Same pattern on Failed task and Question.
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I typed a note, pressed Send back, and it failed with "Nothing changed. Mac Studio didn't answer in time." The main button then read "Try again". Pressing it approved the design, and the typed note was gone. The main button is relabelled whichever action failed. On Failed task, after "Go on without it" fails, "Try again" sits beside it and can mean either retrying the send or retrying the task. From the code, a failed "Send at 8:00 AM" leaves a "Try again" that sends now.
- **Principle:** Error prevention and recovery; no lost input [NNG-H5] [NNG-H9] [NNG-H3]
- **Fix:** Remember the failed action and its text. Leave the pinned buttons with their own labels (Send back / Approve). Put the retry inside the notice and name it: "Send back didn't reach Mac Studio" with a "Send back again" button that resends the same note. Reopening Send back shows the note still filled in.

### R2 · 3 Major · "Bring back" makes the item disappear
- **Element:** Needs me › Put off › Bring back, 393×852, default state
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I put off the Jira question from its page, opened Put off and pressed Bring back. The message said it "is back in your list", but it was in neither the list nor Put off, and the badge stayed at 6. A question an agent is waiting on is lost from view while the app says it returned. In the code, bringing an item back never clears its "gone" mark.
- **Principle:** Visibility of system status; user control [NNG-H1] [NNG-H3]
- **Fix:** On Bring back, clear the item's gone mark, put the row back in its original group and position, raise the badge to 7, and move focus to that row.

### R3 · 3 Major · A scheduled answer can't be found, changed or cancelled
- **Element:** Needs me › lead question, and Question › "Send at 8:00 AM", 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. On Needs me, the item vanishes about a second after "Send at 8:00 AM" and nothing in the list says an answer is waiting to go. On the Question page it says "Goes out at 8:00 AM", but the only action is "Next". Someone who changes their mind before morning has no way to stop or edit the answer.
- **Principle:** User control and freedom; visibility of system status [NNG-H3] [NNG-H1]
- **Fix:** Add a collapsed row beside Put off, "Going out at 8:00 AM" with a count, shown only when there is one. Each entry opens its question. On that page, put "Change answer" and "Send now" in the pinned bar and make "Next" a quieter link. Also show an Undo message straight after scheduling.

### R4 · 3 Major · Send buttons land under the tab bar after picking an answer
- **Element:** Needs me › lead question › Send at 8:00 AM / Send now, 320×568 and 667×375
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Picking an answer reveals the Send buttons below the options, but the page doesn't move. At 320×568 the floating tab bar and New button cover most of both. At 667×375 they are out of view, and the second option is itself behind the tab bar. A click at the centre of the covered third option there opened Ideas. The primary action looks missing or hits the wrong target.
- **Principle:** The correct action must be noticeable and unobstructed [NNG-CW] [NNG-H6] [mobile:HIG-LAYOUT]
- **Fix:** After a pick, scroll so the Send row sits at least 12 pt above the tab bar, respecting Reduce Motion. In compact height, shrink the tab bar on scroll or dock it to one side so it doesn't float over the options.

### R5 · 3 Major · Typed notes are lost when the sheet is closed
- **Element:** Design to approve › Send back sheet › note, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I typed a note, pressed Close and reopened the sheet. The note was gone, with no warning. The code treats the "Waiting on" field in the Later sheet the same way. On a phone, a note is slow to retype and a sheet is easy to dismiss by accident.
- **Principle:** Unsaved input survives in-app actions [NNG-H3] [NNG-H5]
- **Fix:** Keep the text as a draft per item and restore it when the sheet reopens. Clear it only after a successful send. No confirmation dialog is needed if the draft is kept.

### R6 · 3 Major · Adding another Mac has no way out
- **Element:** Macs sheet › Connect a Mac › start step, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Opened from the Macs sheet, the first step's only button is "Scan the code". There is no Cancel or Back, and Cancel on the scan step returns to this same screen. Someone who opened it by mistake is stuck. The heading, "Connect your Mac", is also the first-run one although Macs are already connected.
- **Principle:** User control and freedom; no dead ends [NNG-H3]
- **Fix:** When at least one Mac is connected, show Cancel at the top left of every step and return to the screen the sheet was opened from. Title it "Connect another Mac". Leave first run without Cancel.

### R7 · 2 Minor · Goal states are shown by icon and colour only
- **Element:** Goals › every row, 393×852, dark
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Each goal has a state icon and a coloured thread but no state word, and the icon is hidden from VoiceOver. People must learn the icons, and VoiceOver users don't get the state from them. The theme's own rule is "always with an icon and a word".
- **Principle:** Recognition rather than recall; text alternatives [NNG-H6] [WCAG-1.1.1]
- **Fix:** Start each goal's second line with its state word in the state colour, as Needs me rows do with "Failed 3h" (for example "Paused", "Needs you"), and include it in the row's accessible name.

### R8 · 2 Minor · The keyboard in landscape hides the field being typed in
- **Element:** Question › Your own words, 852×393 with the keyboard up
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With the field focused and text in it, I changed the frame to landscape. The keyboard and the pinned Send bar left about 145 px, showing the background and the first answer. The field and its text were out of view. This was seen on rotation only; focusing the field while already in landscape wasn't tested.
- **Principle:** Focus not obscured [WCAG-2.4.11] [mobile:HIG-KEYBOARD]
- **Fix:** On rotation and on keyboard show, scroll the focused field to 12 pt above whatever covers the bottom. In compact height with the keyboard up, unpin the bar and put a single Send button beside the field.

### R9 · 2 Minor · "Handled for you 3" contradicts its own empty screen
- **Element:** Needs me › Handled for you, state "empty", 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. In the empty state the row still shows 3, but it opens a screen whose text is "Every question came to you today". The two copies of one fact disagree, so neither can be trusted.
- **Principle:** One fact, one place [SEC-7] [NNG-H1]
- **Fix:** Take the count from the same list the screen shows. At zero, hide the row.

### R10 · 2 Minor · Unreachable-Mac rules and names are inconsistent
- **Element:** Needs me › Mac mini rows, state "mac-down"; failure notice on Mac mini items, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With the banner saying Mac mini can't be reached, swiping one of its rows to Later still reports "Put off. Back at 10:41 PM", although Later is disabled on that item's own page. Separately, from the code, the failure notice always blames "Mac Studio", even for items on Mac mini, which sends people to check the wrong machine.
- **Principle:** Consistency; never report success it didn't have [NNG-H4] [NNG-H1] [NNG-H9]
- **Fix:** Use one check per item for swipe, menu and page. Either block Later everywhere while that Mac is unreachable, or allow it everywhere and say "Saved on this phone until Mac mini is back". Fill the failure notice from the item's own Mac.

### R11 · 2 Minor · Focus is lost and Undo is short after an action
- **Element:** Needs me and item pages › after Put off, Send at 8:00 AM, Send back and Bring back, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. After these actions focus drops to the page body, so VoiceOver and keyboard users are likely to restart from the top each time they clear an item. From the code, the Undo message lasts 8 seconds and a second action replaces it. "Marked not needed" and "An agent will look for another way" then have no other way back.
- **Principle:** Focus order; timing adjustable; user control [WCAG-2.4.3] [WCAG-2.2.1] [NNG-H3]
- **Fix:** Move focus to the next row in the group, or to the group heading if none is left. Keep Undo until the next action, and stack undos so two in a row can both be reversed. Keep items marked not needed in a reopenable list for the day.

### R12 · 1 Cosmetic · The away banner cuts the tinted header in two
- **Element:** Needs me › header, state "away", 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The grey banner sits between the tinted title row and the tinted lead question, so one header reads as three bands and the banner competes with the question.
- **Principle:** Sections stay recognisable; the work dominates [SCR-1] [SCR-4]
- **Fix:** Put the banner on the header tint as a quiet inset row with 16 pt side margins and a 12 pt radius, or place it after the lead question's thread.

### R13 · 1 Cosmetic · The line under the title runs unlike facts together
- **Element:** Needs me lead and item pages › meta line, all portrait sizes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. "roon-bridge · Mac Studio · Roon remote · Holds 2 tasks" gives project, Mac, goal and impact the same weight. Nothing says which name is the project and which is the goal, and at 320 and 393 the line breaks mid-list. The useful part, that it holds up 2 tasks, comes last.
- **Principle:** Visual hierarchy; minimalist design [NNG-H8] [SEC-2]
- **Fix:** Use two lines: "Holds 2 tasks" first in the primary text colour, then project and Mac in the secondary colour. Move the goal to the item page, with the goals icon beside it.

## What works

- The away flow matches the brief. It says plainly that nothing can be sent, offers Tailscale once with "Not now", then becomes a simple Try again.
- The lock-screen answer that couldn't reach the Mac shows the answer, the reason and a retry. Opening the question keeps the chosen answer.
- Clear hierarchy and a distinctive look: one lead question you can answer in place, quiet grouped rows, and the thread as a recurring signature. New is the only strong accent on the tab screens.
- Solid basics: no text-contrast failures in the light and dark screens inspected, text grows to 200% without clipping, targets are large enough, and long titles and 64-step threads stay readable.
- In portrait with the keyboard up, the reply field and both Send buttons stay visible. Sending with nothing picked gives a clear message next to the buttons.

## Not checked

- VoiceOver output, and how haptics and motion feel on a real iPhone. The canvas only names the haptic.
- Real Face ID, camera scanning, local-network discovery, Tailscale, notifications and the system keyboard. All are stubs here.
- The large preset, 430×932, and the landscape side safe areas around the Dynamic Island.
- Focusing a field while already in landscape. Only rotating with the keyboard up was seen.
- Not every data state on every screen. The no-permission, denied and handled variants, the New menu, and two undos in a row were not completed with real input.
- Failure of "Send at 8:00 AM", the wrong Mac name in failure notices, the "Waiting on" draft loss and the 8-second Undo were read from the code, not run.
- Whether the design covers everything asked for in the feature list. That document wasn't supplied.
- The composition audit's numbers for Needs me. The audit ran on Ideas; Needs me was judged from screenshots.
- One reviewer finds only some of the problems. A second reviewer or a short usability test would find more [NNG-HE].
