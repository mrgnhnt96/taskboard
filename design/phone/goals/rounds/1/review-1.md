## Verdict

iOS phone app, touch, reviewed as a local canvas build with real mouse, wheel and key input. Sizes: 375×667, 393×852, 430×932 and 320×568 in portrait, and 852×393 and 667×375 in landscape. I also checked light and dark, 200% text and most data states. Not every screen was seen in every combination.

First impression: the screens are organised. Each has one clear header, state-first rows, quiet chrome and one main action within reach. Contrast, target size and layout measurements came back clean on the screens I measured. The problems are in what the actions do to state, not in how the screens look.

There are 14 findings: 4 Major, 7 Minor and 3 Cosmetic. Of these, 13 are caused by this round and 1 was already there (R4, from the shared bar and dock rules).

Top problem: Stop on a task ends the agent on one tap, with no confirmation or undo, and the only way back is starting from scratch. Close behind, starting one task silently un-pauses its goal or passes its review stop, and pausing a goal hides that it has failed.

## Findings

### R1 · 3 Major · Stop on a task acts on one tap and can't be taken back (caused by this round)
- **Element:** Task (T3119, working) › top bar › Stop, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. One tap stops the agent at once, with no question and no undo. The only action left is Start again, which starts from the task's text, so the partial work isn't picked up. Stop all on the goal asks first and promises that Resume picks the agents up again, so the same word behaves in two ways. History doesn't record the stop either.
- **Principle:** Error prevention, user control and consistency [NNG-H5] [NNG-H3] [NNG-H4]
- **Fix:** Reuse the Stop all sheet: title 'Stop this task?', one line saying what happens, and a red 'Stop task' button. On a stopped task make 'Resume' the main action (pick up where it stopped, as goal Resume already does) and 'Start again' the second one. Add 'Stopped' with the time to History.

### R2 · 3 Major · Starting one task silently un-pauses the goal or passes its review stop (caused by this round)
- **Element:** Task › dock › Start now, for a task in a paused goal (Gallery photos) or a goal at a review stop (One header on every page), 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Starting a single task changes the whole goal to Working. A paused goal is no longer paused, and a goal at a review stop loses its Continue button without anyone having reviewed it. The task page says the goal is paused but doesn't warn that Start now will change that.
- **Principle:** Visibility of system status and error prevention; the action does more than its label says [NNG-H1] [NNG-H5] [NNG-CW]
- **Fix:** Keep the goal's own state when one task is started: 'Paused · 1 task working' with Resume, or 'Review stop · 1 task working' with Continue. Only Resume and Continue should clear those states. If starting a task really must resume the goal, say so above the button before Face ID.

### R3 · 3 Major · Pausing a goal hides that it is stuck (caused by this round)
- **Element:** Goal (Releases you can trace, failed) › header and dock after Pause, and its row in Goals, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. After Pause, the header and the Goals row say only 'Paused · No new tasks start'. The failure and its 'See what failed' button are gone, and the goal drops to the bottom of its group. Someone who pauses because something failed loses sight of what failed. From the code, a goal waiting on a question or a design behaves the same way.
- **Principle:** Visibility of system status and recovery from errors [NNG-H1] [NNG-H9]
- **Fix:** Treat paused as a second fact, not a replacement. Header: 'Failed · Paused' with the failed task's line kept. Dock: Resume plus 'See what failed' (or Answer, or See the design). Keep the goal's place among the stuck goals until the problem is dealt with.

### R4 · 3 Major · At 200% text the main action and Back scroll out of reach (already there)
- **Element:** Goal › top bar and dock at 200% text, 375×667 and 393×852 (Task uses the same bar and dock)
- **Evidence:** Confirmed
- **Problem:** Already there: the rules come from the shared bar and dock styles, but they hurt most on these long pages. At 200% text the bar and dock stop sticking. On Roon remote, Answer and Pause sit at the end of about 3,400 px of scrolling on a 667 px screen, with nothing at the top to say they exist. Back and Stop all scroll away too, and task text runs under the clock.
- **Principle:** Primary actions within reach and noticeable; nothing under the status bar; text scaling [mobile:HOOBER-13] [mobile:HIG-LAYOUT] [mobile:HIG-TYPE] [NNG-CW]
- **Fix:** In portrait, keep the bar and dock sticky at 200%. Cap their button text at about 1.4× so the dock stays near 110 px. If height is short, keep only the main action docked and put the second one in the header. Always keep an opaque strip as tall as the status bar.

### R5 · 2 Minor · A ready goal still says Ready while one of its tasks is working (caused by this round)
- **Element:** Goal (A contact form that reaches someone) › header and dock after starting one task, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The task row says Working, but the header says Ready, the count says '4 tasks', and the dock still offers Run later and Run now. There is no Pause or Stop all, and the goal stays outside Running in the list. From the code, a goal with a set start time does the same.
- **Principle:** Visibility of system status; one fact shown two ways that disagree [NNG-H1] [SEC-7]
- **Fix:** Once a task runs, show the goal under Running as '1 task working', with Stop all in the top bar. Keep 'Run the rest' as the main action, since the other tasks haven't been started.

### R6 · 2 Minor · The usage limit doesn't show until you try to run something (caused by this round)
- **Element:** Goals and Goal in the 'Usage limit reached' state, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Goals looks the same as on a normal day, and running goals still say Working. The limit appears only after you run a goal ('Held until 11:10 PM'), and that goal's tasks still say just Planned. You can't tell why nothing is moving.
- **Principle:** Visibility of system status [NNG-H1]
- **Fix:** Use the notice already used for an unreachable Mac at the top of Goals: 'Usage limit reached. Work starts again at 11:10 PM.' Show 'Held until 11:10 PM' as the reason on each held task.

### R7 · 2 Minor · Close on a backlog item reads as closing the page (caused by this round)
- **Element:** Backlog item › dock › Close, and Backlog › swipe action Close, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Close here means the item isn't worth doing, but every sheet uses the same word and button style to dismiss itself. Someone finished reading can tap it and take the item off the backlog. The accessible name on the row says 'Close, not worth doing', so the clear wording exists but isn't visible. Undo softens the mistake.
- **Principle:** Same word, same meaning; labels that match the result [NNG-H4] [NNG-H2] [NNG-CW]
- **Fix:** Label it 'Not worth doing' on the page. If the swipe action needs to be shorter, use 'Drop' and 'Dropped' in both places and in the undo bar.

### R8 · 2 Minor · Goals that are working sit below every stuck goal under one heading (caused by this round)
- **Element:** Goals › Running, 393×852 and 375×667
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Running holds Needs you, Design ready, Failed, Terminal closed, Review stop, Working and Paused. Stuck goals first is right, but the first goal that is really working starts about 1,000 px down, below the first screen. The heading also calls failed and paused goals running. 'What is running now' takes a scroll and a read of every row.
- **Principle:** Sections named for what they hold, in order of use [SEC-1] [WCAG-2.4.6] [NNG-H2]
- **Fix:** Keep the order but split the group into two headings: 'Stuck' (question, design, failed, terminal closed, review stop) and 'Running' (working, then paused). If the three prescribed groups must stay, add a count line under Running, such as '6 stuck, 2 working', that jumps to the first working goal.

### R9 · 2 Minor · On a small phone in landscape a notice leaves no task in view (caused by this round)
- **Element:** Goal at 667×375, no Mac reachable; also Search with the keyboard up at 852×393
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The tinted header, its actions and the notice fill the screen down to the tabs, so no task row is visible and the first wave heading is cut at the edge. In Search, the keyboard leaves one partly cut result.
- **Principle:** Short heights leave room for content [WCAG-1.4.10] [mobile:HIG-LAYOUT]
- **Fix:** At compact height, drop the 208 px minimum height the header takes when there is a notice. Show the notice as one line beside the state, and leave out the project line. Aim for a header under 130 px so at least two task rows show. In Search, use one-line result rows at compact height.

### R10 · 2 Minor · Changing a start time doesn't show the time already set (caused by this round)
- **Element:** Goal › Change start time sheet and Pick a time, after setting 11:00 PM tomorrow
- **Evidence:** Confirmed
- **Problem:** Caused by this round. When the set time was picked on the wheel, the sheet marks nothing as current. From the code, the wheel also opens on the value last used for any goal or task, not on this item's time, so a small change can start from the wrong day.
- **Principle:** Recognition rather than recall; visibility of status [NNG-H6] [NNG-H1]
- **Fix:** Show the current time on the 'Pick a time' row with the same tick as the presets: 'Pick a time · 11:00 PM tomorrow'. Open the wheel on this item's own time, and on the next quarter hour when none is set.

### R11 · 2 Minor · The jump to another wave disappears once you scroll (caused by this round)
- **Element:** Goal › Tasks › wave picker and its sheet, 'Long text, 64 tasks' state, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The picker sits at the top of the list and scrolls away, so a second jump means scrolling back through dozens of tasks. The sheet opens at wave 1 and doesn't mark the current wave.
- **Principle:** Frequent controls stay in view; show where you are [SEC-8] [NNG-H1] [NNG-H7]
- **Fix:** Keep the picker in view: once the header has scrolled away, make the middle of the top bar the control ('Wave 8 of 12'). In the sheet, tick the current wave, scroll it into view and put focus on it.

### R12 · 1 Cosmetic · The plan warning on a ready goal gives no next step (caused by this round)
- **Element:** Goal (Taskboard in Spanish and German) › Tasks › notice above Wave 1
- **Evidence:** Confirmed
- **Problem:** Caused by this round. It says two tasks change the same file and one may undo the other, right above Run now. It doesn't say what to do, and the task names aren't links. It also uses the icon that elsewhere means an agent is asking you something.
- **Principle:** Messages say what to do next; one icon, one meaning [NNG-H9] [NNG-H4]
- **Fix:** Make both task names links and add the way forward, for example 'Fix this on the Mac before you run it' or 'Run them one after the other'. Use a warning icon instead of the question icon.

### R13 · 1 Cosmetic · Undoing one closed item drops the undo for the others (caused by this round)
- **Element:** Backlog › undo bar after closing two items in a row
- **Evidence:** Likely
- **Problem:** Caused by this round. In the code, reopening an item clears the whole list of pending undos. After closing two items and undoing one, the other can no longer be undone from the bar. I read this in the code and didn't drive it.
- **Principle:** Two deletes in a row can both be undone [NNG-H3]
- **Fix:** Remove only the reopened item from the undo list and show the bar again for the one before it.

### R14 · 1 Cosmetic · The empty screens stop at one line (caused by this round)
- **Element:** Goals ('No goals yet') and Backlog ('Nothing in the backlog'), 430×932, 'Nothing to show' state
- **Evidence:** Confirmed
- **Problem:** Caused by this round. A new user sees one heading on a blank screen. Nothing says how a goal gets there or that the plus button makes one.
- **Principle:** Empty states offer a way forward [mobile:NNG-EMPTY] [NNG-H10]
- **Fix:** Add one sentence and one plain text action under each heading. Goals: 'Goals group tasks that run in order.' with 'New goal'. Backlog: 'Follow-ups and bugs that agents find land here.' Keep the plus as the only filled blue button.

## What works

- State always comes as an icon, a word and a colour together, so rows read without relying on colour.
- Measured well: at 393×852, inspect reported no contrast, field-edge or target problems at a 44 pt minimum on Goals, Goal, Task and Backlog in light and dark, or on Backlog item in dark.
- The connection states are strong. Each notice says what is wrong, how old the data is and what to do, and reading stays available while sending is off.
- Failed and already-handled actions say what happened in plain words beside the button ('Not stopped. Mac Studio didn't answer in time.' with 'Stop again').
- Sheets behave: Esc returns focus to what opened them, they stay inside the screen when it shrinks, and Stop all explains its effect clearly.
- Earlier owner corrections are respected: no tabs per wave, no devices listed, run settings read-only, and counts that add to the bar instead of repeating it.

## Not checked

- VoiceOver output, a real iPhone, the real iOS keyboard and time wheel, haptics, motion and Reduce Motion: the canvas can't show them.
- Face ID being refused or cancelled, and real network delay: these are stubbed.
- Needs me, Releases, New's forms and the inside of Ideas: designed elsewhere, so only their stand-ins appear here.
- Touch gestures as real touch: I used mouse, wheel and keys, and didn't separately test pinch, edge swipe back or thumb reach.
- Not every combination of size and state. 430×932 was seen only on Goals and Backlog in the loading, empty and Local Network off states, and 320×568 only on Goal. The One Mac state wasn't viewed.
- Inspect measurements at 200% text, at 320 wide and in landscape: those were judged from screenshots. Backlog item was measured in dark only, and Search and the sheets weren't measured.
- Icon and progress-bar contrast (WCAG 1.4.11), which inspect doesn't compute.
- The composition audit ran on Task only, and I didn't read its blurred image. The composition judgements come from full screenshots.
- The Search no-match screen and the Which Mac, Which project and New menu sheets: opened and closed correctly, but I didn't review their screenshots.
- The test browser closed unexpectedly twice. Rerunning the same steps worked, so I didn't count it against the design.
- One reviewer finds only some of the problems. A second reviewer or a short usability test will find more [NNG-HE].
