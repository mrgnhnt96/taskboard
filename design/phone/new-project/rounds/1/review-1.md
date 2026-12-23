## Verdict

iOS, touch, compact width. I used the canvas build with real taps, clicks, keys and wheel. Sizes: 320×568, 375×667, 393×852 and 430×932 portrait, plus 667×375 and 852×393 landscape. I also checked 200% text, dark mode and all nine data states. The evidence is the running prototype, its measurements and its code.

First impression: the writing page is calm and ordered. It reads project, then words, then actions, and the project is now the first thing you see. Changing project takes two taps, or a few letters and return, and keeps your words and the keyboard. The core of the request is met.

There are 8 findings: 0 catastrophes, 3 major, 4 minor and 1 cosmetic. The top problem is a kept draft. It takes over New for every project: the menu only says "Draft", tapping it opens a different project from the one on screen, and there is no way to start fresh for the project you are looking at. The other two majors are a planned goal that leaves no trace on Goals, and "Start now" falling off the bottom of a 375×667 phone at 200% text.

## Findings

### R1 · 3 Major · A kept draft takes over New for every project (caused by this round)
- **Element:** Goals › New menu › Task or Goal with a kept draft, then the writing page; 393×852, seen in 'A draft for another project' and by keeping a goal draft by hand
- **Evidence:** Confirmed
- **Problem:** With Goals filtered to taskboard, the menu says only "Task  Draft". Tapping it opens roon-bridge with old words. The same happened with a goal draft for taskboard while Goals showed mac-release. Nothing names the draft's project before the tap, and nothing offers a new item for the project on screen. To start fresh you must Cancel, delete the draft and open New again, or type over it. This undoes the round's promise that new work starts in the project you are looking at, and it invites sending work to the wrong project.
- **Principle:** Match what the user expects and prevent wrong-project slips; keep an exit that doesn't cost work [NNG-H5] [NNG-H3] [NNG-H6] [NNG-CW]
- **Fix:** Name the draft's project in the menu: "Draft · roon-bridge". When it differs from the project on screen, make New › Task open an empty page for the project on screen and list the draft as its own row, "Task draft · roon-bridge". Keep one draft per kind and project so neither overwrites the other.

### R2 · 3 Major · A goal you just planned leaves no trace on Goals (caused by this round)
- **Element:** New goal › Plan › Back › Goals list; 393×852, default
- **Evidence:** Confirmed
- **Problem:** After you send a goal and go Back, Goals shows no row and no message for it, although planning is meant to carry on when you leave. The code adds a list of made goals to Goals, but nothing ever fills it. In my run an older message, "Add a sleep timer started in midna", was still showing, which points at the wrong thing. People can't tell whether the goal was sent, or to which project, and may send it again. A task does get a message naming its project. Part of this may be a prototype gap, but the state isn't designed anywhere.
- **Principle:** Show progress toward the goal after the action [NNG-H1] [NNG-CW]; announce status messages [WCAG-4.1.3]
- **Fix:** Add the new goal at the top of Goals as a row with its words, "Planning · Mac Studio", that opens its Plan page. On Back, replace any older message with "“<goal>” is being planned in taskboard" and an Open action. If the Goals filter hides that project, the message still names it.

### R3 · 3 Major · At 200% text the main action falls off a small phone (the project line is from this round; the bottom bar that scrolls away was already there)
- **Element:** New task › action bar; 375×667 and 320×568 at 200% text
- **Evidence:** Confirmed
- **Problem:** At 375×667 with a two-word title, "Start now" sits half below the screen edge, under the home indicator. With the Title focused, the keyboard is pushed below the screen too. At 320×568 with a long project name, the project line alone is 234 px tall and both Save and Start now are more than 900 px below the fold. The design's own rule says the top bar and buttons stay on screen at 200%, with their words held to 22 px, but Cancel, Task, Save and Start now all grow to about 33 px. The project line adds about 95 px above the fields. 393×852 fits.
- **Principle:** Text can grow to 200% without losing function [WCAG-1.4.4]; the submit button stays visible with the keyboard up [mobile:HIG-KEYBOARD]; THEME.md, 200% text
- **Fix:** Hold Cancel, the kind title, Save and Start now to 22 px at 200%. Keep the action bar stuck to the bottom and let only the words scroll. With the keyboard up on a short screen, show only Start now. At 200%, hold the project name to two lines and drop the Mac name to the chooser, so the line stays under about 100 px.

### R4 · 2 Minor · "Start now" disappears with no reason for a project without a checkout (caused by this round)
- **Element:** New task › action bar with print-shop chosen; 375×667
- **Evidence:** Confirmed
- **Problem:** When you change to print-shop, Start now vanishes and Save turns into the filled blue button in its place. Nothing says why. Someone who meant to start the task may tap the blue button from habit and only save it. The goal page handles the same project well: "No checkout on Mac mini, so a goal can't run there."
- **Principle:** Explain a changed or missing action [NNG-H1] [NNG-H9]; same situation, same treatment [NNG-H4]
- **Fix:** Show the notice the goal page uses, above the buttons: "No checkout on Mac mini, so this can only be saved." with Change project. Keep it for as long as that project is chosen.

### R5 · 2 Minor · Landscape: focus reaches Start now before the project (caused by this round)
- **Element:** New task › top bar with the keyboard up; 667×375 and 852×393
- **Evidence:** Confirmed
- **Problem:** On screen the row reads Cancel, Task, project, Start now. Keyboard focus goes Cancel, Task, Start now, project, because the project line is moved with CSS order only. Keyboard users reach the send action before the project it will go to, and VoiceOver is likely to read it in the same order.
- **Principle:** Focus and reading order follow the visual order [WCAG-2.4.3] [WCAG-1.3.2]
- **Fix:** Put the project line before the Start now button in the markup, and remove the order: 1 and order: 2 rules. In portrait that bar button is hidden, so nothing changes there.

### R6 · 2 Minor · The Goals project filter is still a long plain list (already there; its sheet is in this round's code)
- **Element:** Goals › project filter › Show project sheet; 393×852, 14 projects
- **Evidence:** Confirmed
- **Problem:** The filter now decides which project new work starts in, but it is still one alphabetical list of 14 plus All. It has no find field and no Recent group, and the last rows start below the fold. The same choice on the writing page has both. People learn two ways to pick a project, and the slower one comes first.
- **Principle:** Consistency [NNG-H4]; shortcuts for frequent choices [NNG-H7]
- **Fix:** Use the same chooser here: All projects first, then Recent (3), then Other projects, with Find a project when there are more than 8.

### R7 · 2 Minor · Return picks a project without showing which one, and does nothing on a blocked match (caused by this round)
- **Element:** Project chooser › Find a project › return key; 375×667, one Mac unreachable, and 393×852
- **Evidence:** Confirmed
- **Problem:** Return chooses the first available match, but no row is marked as the one it will take, so with several matches you learn which only after the page closes. When the only match can't be used ("print" finds print-shop, "Can't reach Mac mini"), return does nothing at all, and the key seems broken.
- **Principle:** Visibility of status [NNG-H1]; error prevention [NNG-H5]
- **Fix:** While there are letters in the field, give the first available row the sunken background and move that mark as the matches change. When every match is blocked, keep the page open and announce the row's reason, for example "print-shop: can't reach Mac mini".

### R8 · 1 Cosmetic · The can't-reach notice hides the Details field on a small phone (caused by this round)
- **Element:** New task › Details, with the notice and keyboard showing; 375×667, one Mac unreachable
- **Evidence:** Confirmed
- **Problem:** The project line, the notice, the buttons and the keyboard together leave only the Details label showing. The field itself sits under the action bar until you scroll.
- **Principle:** Fields stay visible with the keyboard up [mobile:HIG-KEYBOARD]
- **Fix:** While the keyboard is up at heights under about 700, put the reason inside the project line in place of the Mac name ("mac-release · Can't reach Mac mini") and drop the separate notice. The line already opens the chooser, so Change project isn't lost.

## What works

- New work starts in the project Goals is showing, and the project is the first thing on the page, on Task, Goal, Idea and Backlog item alike.
- Changing project keeps your words, the cursor and the keyboard. Recent plus Find makes it two taps, or a few letters and return, and "print shop" still finds print-shop.
- The chooser scales to the set: with three projects on one Mac it is a short plain list with no find field and no Mac names.
- Problems are stated in place: unreachable projects are greyed with the reason, a failed start keeps the words and offers Start again, and a started task's message names its project.
- The measurements found no text contrast failures in the light and dark views I inspected, and no page errors came up in any step.

## Not checked

- Real devices and the real iOS keyboard. The prototype draws its own keyboard, so return-key labels, autocorrect and the exact space left are unproven.
- VoiceOver output. I read names, roles and focus order from the page, not from a screen reader.
- Face ID, haptics, motion, dictation with the real microphone, and real network timing. All are stubs here.
- Changing project while dictating, and changing the kind (Task to Goal) while drafts exist.
- The landscape status bar overlapping Cancel and Start now in the prototype. iPhones normally hide it in landscape, so I took it as the canvas frame. Check it on a device.
- The composition audit script and its blurred screenshot. Composition was judged from ordinary screenshots.
- Dark mode was inspected on the task page and chooser only, not on every state or on the goal page. At 200% text I didn't check landscape.
- Needs me, Ideas, Search, Releases and the goal page, which are separate designs. The Goals and Plan pages were used only as steps in the flow.
- With the keyboard up in landscape, Save isn't available until you dismiss the keyboard. That follows the theme's rule of one Send beside the field, so it isn't a finding.
- One reviewer finds only some of the problems. A second reviewer or a short usability test would find more [NNG-HE].
