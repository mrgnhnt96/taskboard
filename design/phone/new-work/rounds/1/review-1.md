## Verdict

This is an iPhone (iOS) design of 13 screens: New goal, task, idea and backlog item, Plan, Ideas, Releases and Macs. I drove the local canvas build with real clicks, typing and keys, mainly at 393×852. I also spot-checked it at 667×375 with the keyboard up, at 320×568 with 200% text, in dark mode and in most data states, and I read the code. At first glance it looks organised, not cluttered: one clear title, one filled action per screen, quiet lists and consistent state colours. The problems are in behaviour, not looks. There are 17 findings: 2 catastrophes, 4 major, 8 minor and 3 cosmetic. All 17 are caused by this round. The top problem is that typed words get lost. Switching kind deletes details and overwrites another draft, and leaving an idea deletes an unsent answer, which breaks the theme's rule that nothing typed is lost.

## Findings

### R1 · 4 Catastrophe · Switching kind deletes details and overwrites another draft
- **Element:** New goal / task / idea / backlog item › top bar › kind menu, 393×852, default
- **Evidence:** Confirmed
- **Problem:** I typed a task title and details, switched to Goal and back, and the details were gone. With a goal draft already kept, switching a task draft to Goal replaced the goal draft. Neither case warns or offers Undo. In the code, 'Change the words and plan again' and 'Stop planning' overwrite the goal draft the same way (read, not tested). Caused by this round.
- **Principle:** User control and freedom, error prevention [NNG-H3] [NNG-H5]; THEME.md: unsent text is kept per item until it's sent
- **Fix:** When the new kind has no Details field, append the details to the words as a second paragraph, or keep them hidden and restore them on switching back. If the target kind already has a draft, don't overwrite it: ask 'You have a goal draft' with 'Keep both' and 'Replace it'. Use the same check in Stop planning and Change the words.

### R2 · 4 Catastrophe · An unsent answer is lost on Back
- **Element:** Idea › question › Your own words, 393×852, default
- **Evidence:** Confirmed
- **Problem:** I typed an answer, tapped Back and reopened the idea. The field was empty, with no warning. Looking something up in another idea or taking a detour costs the user the answer. Caused by this round.
- **Principle:** Unsaved input survives in-app actions [NNG-H3] [NNG-H5]; THEME.md: nothing typed is lost
- **Fix:** Keep the typed answer and the chosen option per idea and per question, and clear them only when Send answer succeeds. Show 'Draft' on that idea's row in Ideas.

### R3 · 3 Major · Plan it sits where Send belongs and skips the questions
- **Element:** Idea with 2 questions › pinned action bar, 393×852 with the keyboard up; 667×375 with the keyboard up
- **Evidence:** Confirmed
- **Problem:** While someone types an answer, the filled Plan it button is directly under the field and Send answer is hidden behind the bar. Tapping Plan it starts planning at once with both questions open and the typed answer unsent, and nothing says so. In landscape with the keyboard up, neither button is visible. Caused by this round.
- **Principle:** Users must notice the correct action and link it to the result they want [NNG-CW]; error prevention [NNG-H5]; submit stays visible with the keyboard up [mobile:HIG-KEYBOARD]
- **Fix:** While a question is open, make Send answer the pinned filled button, and put it in the top bar at compact height as New goal does with Plan. Move planning to a quiet 'Plan it without answers' button. If an answer is typed, send it before planning.

### R4 · 3 Major · Dropping a goal or cancelling a cut can't be undone
- **Element:** Plan › More › Drop the goal; Release waiting › Cancel the cut, 393×852
- **Evidence:** Confirmed
- **Problem:** Each takes effect in one tap, with no confirmation and no Undo. When the plan was opened from an idea, dropping it returns to the idea page with no message at all. Dropping an idea does offer Undo, so people will expect it here too. Caused by this round.
- **Principle:** Destructive actions can be undone or ask first [NNG-H3] [NNG-H5]; consistency [NNG-H4]; visibility of status [NNG-H1]
- **Fix:** Show 'Goodnight fade dropped · Undo' and 'v3.2 won't be cut · Undo', kept until used, dismissed or the tab changes. Draw the notice on pushed pages too, above their action bar, not only on tab screens.

### R5 · 3 Major · A plan that can't run still says 'Plan ready' and offers Run now
- **Element:** Plan › header, 'It didn't run' and action bar, 393×852, state: Plan has a problem
- **Evidence:** Confirmed
- **Problem:** The header says 'Plan ready' and the body says 'It didn't run'. The main button is still Run now, although two tasks change the same file and nothing has been fixed. The way forward, 'Change the words and plan again', is hidden under More. People will likely run it again and fail again. Caused by this round.
- **Principle:** Help users recognise and recover from errors [NNG-H9]; one fact, one place [SEC-7]
- **Fix:** Change the header to 'Can't run yet' with the problem icon and tint. Make the filled button 'Plan it again', which sends the conflict back to Claude, and put 'Change the words' beside it. Hide Run now and Run at 8:00 AM until the plan passes.

### R6 · 3 Major · Dictation overwrites edits and ignores the chosen field
- **Element:** New goal and New task › Dictate, 393×852, listening
- **Evidence:** Confirmed
- **Problem:** Text I typed while it was listening was replaced when the next words arrived. On New task, dictating with Details focused put the words in Title. Speech is simulated here, but this is the behaviour the design specifies. Caused by this round.
- **Principle:** User control and freedom [NNG-H3]; consistency with iOS dictation, which inserts at the cursor [NNG-H4]
- **Fix:** Insert spoken words at the cursor of the field that last had focus, defaulting to the first field. Only change the words from the current utterance. If the user types, commit what was heard so far and continue from the new cursor.

### R7 · 2 Minor · The usage limit is mentioned only after Run now
- **Element:** Plan › action bar, 393×852, state: Usage limit close
- **Evidence:** Confirmed
- **Problem:** Before running, the bar shows only Run at 8:00 AM and Run now. After Face ID, the page says 96% is used and work waits until 11:20 PM. The waiting page then offers only 'Run it anyway', so the run can't be called off. Caused by this round.
- **Principle:** Error prevention [NNG-H5]; user control and freedom [NNG-H3]
- **Fix:** Show the '5-hour limit is 96% used' line above the buttons before the tap, and change the main button to 'Run at 11:20 PM' with 'Run it anyway' beside it. Add 'Don't run it' to the waiting page.

### R8 · 2 Minor · An idea doesn't show that it has been planned
- **Element:** Idea, after Plan it and Back, 393×852
- **Evidence:** Confirmed
- **Problem:** After planning from an idea and going back, it still says '2 questions' and still offers Plan it. Nothing links to the plan, so a second plan can be started by mistake. Caused by this round.
- **Principle:** Visibility of system status [NNG-H1]; progress after an action [NNG-CW]
- **Fix:** Set the idea to 'Planning', then 'Plan ready', in its header and its Ideas row. Replace Plan it with 'Open the plan' while a plan exists.

### R9 · 2 Minor · A started task leaves no trace
- **Element:** New task › Start now → Ideas, 393×852
- **Evidence:** Confirmed
- **Problem:** Starting a task lands on Ideas with only 'Started on Mac Studio'. The message doesn't name the task or link to it, and the task isn't on the screen shown. Once it's dismissed, the user has to guess where the task went. Caused by this round.
- **Principle:** Visibility of system status [NNG-H1]; progress toward the goal [NNG-CW]
- **Fix:** Return to the screen the user came from and say '“Fix clock” started on Mac Studio · Open', where Open goes to the running task.

### R10 · 2 Minor · Research can't be stopped
- **Element:** Idea, researching state › whole page
- **Evidence:** Confirmed
- **Problem:** In the code, a researching idea has no action bar and no More menu. Someone who sent the wrong idea can't stop it, although it uses Claude's limit. Planning does have Stop planning. Caused by this round.
- **Principle:** User control and freedom [NNG-H3]; consistency [NNG-H4]
- **Fix:** Add a quiet 'Stop researching' button in the action bar, matching Stop planning. It returns the idea to 'Not looked into' with its words kept.

### R11 · 2 Minor · Cancel and the kind menu overlap at large text
- **Element:** New goal and New task › top bar, 320×568, 200% text
- **Evidence:** Confirmed
- **Problem:** The end of 'Cancel' is drawn under 'Goal' or 'Task', so both are hard to read and their tap areas overlap. A tap on the end of Cancel can open the menu instead. Caused by this round.
- **Principle:** Resize text to 200% without overlap [WCAG-1.4.4]
- **Fix:** Stop centring the kind menu absolutely. Lay the bar out as a row with an 8 px gap, and move the kind menu to its own line under Cancel when the two don't fit.

### R12 · 2 Minor · Releases mixes one project with all projects
- **Element:** Releases › project header, In progress, Not released yet, 393×852 and 667×375
- **Evidence:** Confirmed
- **Problem:** The header and Cut a release are about taskboard. In progress then lists roon-bridge, mac-release and studio-site, and Not released yet goes back to taskboard without saying so. The changes going into the cut are separated from the Cut button by three other projects' releases. Caused by this round.
- **Principle:** One job per section, related things together [SEC-1] [SEC-2]
- **Fix:** Put In progress for all projects first. Follow it with the project block: project menu, '9 changes since v2.4.1', Cut a release, Not released yet and past releases, all for that project.

### R13 · 2 Minor · Voice is the quietest control on New goal
- **Element:** New goal › action bar and empty page, 393×852
- **Evidence:** Likely
- **Problem:** Writing a goal by voice is meant to be the centrepiece. On the empty page, the microphone is a small grey circle in the bottom-left corner, beside a wide Plan button that has nothing to plan yet. The space above is blank, so voice is easy to miss. Caused by this round.
- **Principle:** The primary content draws the eye first [SCR-1] [SCR-2]
- **Fix:** While the page is empty, make 'Speak your goal' the wide filled button with the microphone icon, and keep Plan out of the bar. Once there are words, switch to today's layout, with Plan filled and the microphone round.

### R14 · 2 Minor · Cancelling a cut keeps the notes but resets the rest
- **Element:** Cut a release › Name, When and goals
- **Evidence:** Confirmed
- **Problem:** Notes survived Cancel and reopening when I tested it. In the code, the name, the timing and the chosen goals reset each time the form opens. Someone who returns sees their notes and may assume the rest is as they left it, then cut under the wrong name or at the wrong time. Caused by this round.
- **Principle:** Unsaved input survives in-app actions [NNG-H3]; error prevention [NNG-H5]
- **Fix:** Keep all four values per project until the cut is sent. Reset them only when the project's last release changes.

### R15 · 1 Cosmetic · Agents are working while work hours are closed
- **Element:** One Mac › header and Work hours, 393×852, default and on Tailscale
- **Evidence:** Likely
- **Problem:** The header says '4 agents working on 3 goals' and Work hours says 'Closed until 8:00 AM', with a Work tonight button. It's unclear whether work is happening or what Work tonight would change. Caused by this round.
- **Principle:** Visibility of system status [NNG-H1]; one fact, one place [SEC-7]
- **Fix:** If running work is allowed to finish, say so in the row: 'Closed until 8:00 AM. 3 goals are finishing.' Otherwise make the sample data agree.

### R16 · 1 Cosmetic · Small alignment slips
- **Element:** Idea › answer options; Plan and Idea › More; New goal › line above Project, 393×852
- **Evidence:** Confirmed
- **Problem:** Answer options run to within about 1 px of the screen edges, while the field below them keeps a 16 px margin. The More icon sits about 22 px inside the right margin, but the back arrow lines up on the left. The empty outlined line above Project looks like a stray double border. Caused by this round.
- **Principle:** Sections and rows share edges [SCR-4]
- **Fix:** Give the options the 16 px margin. Move the More icon so its right edge meets that margin, keeping its 44 pt target. Draw a plain 1 px divider until there is something for the line to show.

### R17 · 1 Cosmetic · Face ID icon on buttons that don't ask for it
- **Element:** 'Already in the backlog' sheet › buttons, state: Already handled
- **Evidence:** Confirmed
- **Problem:** In the code, the sheet opens after Face ID has passed and its buttons don't ask again, yet they carry the Face ID icon. Elsewhere that icon means a check is coming. Caused by this round.
- **Principle:** Consistency and standards [NNG-H4]
- **Fix:** Remove the icon from the sheet's buttons, or move the Face ID check to the button that actually starts the work.

## What works

- The main voice flow works from start to finish: dictate, Plan, planning steps, plan, then Run now with Face ID.
- The plan is easy to scan: what done means, numbered groups, tasks that open for detail, and a clear flag where work stops for you. The 64-task version stays short with 'Show all 18'.
- Connection problems are clear. Away, no Mac reachable and Local Network off each say what's wrong and offer a next step. One Mac shows both ways to reach it, and Tailscale stays optional.
- The automated check found no text contrast failures in the light default state at 393×852 (10 screens) or in dark mode (6 screens). In light mode, no control was under 44 pt.
- New goal keeps Plan reachable in landscape with the keyboard up by moving it to the top bar.

## Not checked

- VoiceOver output, real iPhones, haptics, motion and Reduce Motion.
- Real dictation, Face ID, the iOS keyboard, the network and Tailscale. The prototype simulates all of them.
- Needs me, Goals, the Backlog list, a running goal's page and Connect a Mac. They belong to other designs and are placeholders here.
- The 375×667 and 430×932 sizes, and the 852×393 and 932×430 landscape sizes. I only tested landscape by resizing to 667×375, where the drawn status bar overlapped the top bar and scrolled content. I couldn't tell whether that is the canvas or the design, so check the landscape safe areas on a device.
- Contrast in the problem, limit and connection states, except One Mac while away. In dark mode I didn't measure New task, New idea, New backlog item, Cut, One release or Macs.
- The loading, one-Mac, Mac-down and failed-to-send states with real input. I captured the empty Releases screen but didn't review it.
- On One Mac: Work tonight, the alert switches and Disconnect.
- The composition audit script and its blurred view. I judged composition from normal screenshots.
- The browser closed partway through, so the later checks ran in a fresh session.
- One reviewer finds only some of the problems. A second reviewer or a short usability test would find more.
