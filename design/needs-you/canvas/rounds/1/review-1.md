## Verdict

macOS desktop app (GPUI) drawn as an ultrahand canvas. I used real mouse, wheel and keyboard input at macbook 1440×900 in dark and light, desktop-fhd 1920×1080, desktop-qhd 2560×1440 and app-min 900×560, plus 900×560 at 200% text. I walked the default, one, empty, loading and down states and measured each with `inspect`. This round's request is met. The orange fill and orange body text are gone, and the cards are neutral. Measured text contrast has no failures in either scheme. Each question shows its options once, as one aligned table. Long labels wrap instead of being cut off. The no-option card has a single primary "Open new terminal". Blurred, the page reads as organised: the queue is clearly the main column, and Today, Ideas, Later and Handled sit quietly to the side or below it. I found no Catastrophe or Major problems: 11 Minor and 2 Cosmetic. The top problem is how answers send. A single-pick option sends on one click or one number key. Its row looks almost the same as the radio rows that wait for Send, and the 6-second Undo toast can't be held open. The owner's complaint that Later and More repeat on every card is only half addressed: they are quieter, but "Later" still appears about 17 times on the Many view. All findings are caused by this round unless marked otherwise.

## Findings

### R1 · 2 Minor · One click or keypress sends an answer, and nothing shows that it will (caused by this round)
- **Element:** Needs you › Agents waiting › question card › option rows of a single-pick question (T4120, T4160, T4170), all sizes
- **Evidence:** Confirmed
- **Problem:** Clicking "Raspberry Pi" sent the answer at once: "Sending…", then the card left and a toast said "Answered T4120: Raspberry Pi". Pressing 1–9 on the current card does the same. These rows look nearly the same as the radio and checkbox rows on T4133 and T4140, where a click only selects and Send is needed. The only difference is a numbered square instead of a circle. So people can't predict whether a click commits, and on a question like today's "Delete all unused" a slip reaches the agent.
- **Principle:** Visibility of system status, plus error prevention: show what an action will do before it happens [NNG-H1] [NNG-H5]; same look, same behaviour [NNG-H4]
- **Fix:** Give single-pick rows a trailing "Send ›" label, in --muted, that turns --accent-fg on hover and focus. Add a 12px caption under the options: "Pick one to send it · 1–3". Hold the answer in the client until the Undo window ends, and only then send it to the agent, so Undo really takes it back.

### R2 · 2 Minor · The Undo toast closes after a fixed 6 seconds (caused by this round)
- **Element:** Needs you › toast "Answered …" and "… moved to Later" with Undo, all sizes
- **Evidence:** Confirmed
- **Problem:** `toast()` hides the toast after 6000 ms, and hovering or focusing it doesn't stop the timer. Someone who looks away, or tabs to Undo slowly, loses the only way to take back an answer, a Later or a Dismiss.
- **Principle:** Timing adjustable [WCAG-2.2.1]; undo that lasts long enough to reach [NNG-H3]
- **Fix:** Pause the timer while the pointer is over the toast or focus is inside it, and restart it at 6 s on leave. Keep the last action undoable with Cmd+Z until the next action. Let a following answer replace the toast and keep both undoable.

### R3 · 2 Minor · Later and More still repeat on every card and row (caused by this round: the request is only partly met)
- **Element:** Needs you › every question card header and every Decide, Your to-dos and Stopped row, Many waiting state
- **Evidence:** Confirmed
- **Problem:** The owner named the repeated Open new terminal, Later and More as part of what feels old. The design keeps "Later ⌄" as a text button plus "•••" on all 8 cards and 9 rows, so the Many view shows about 17 "Later" labels in a column down the right edge. The eye scans past the same words again and again.
- **Principle:** Everything earns its place: frequent in view, repeated chrome kept quiet [SCR-5] [SEC-8] [NNG-H8]
- **Fix:** Keep only the 28px "•••" button always visible. Show "Later ⌄" only on the current card (set by hover, focus or ↑↓) and on hover elsewhere. Also put "Later ›" as the first item of the More menu with the shortcut L, so it's never reachable only by hover. Do the same for the ghost "Open new terminal": show it on the current card and in More, and keep it always visible only on cards without options.

### R4 · 2 Minor · The longest label sets where descriptions start, so short labels sit far from their meaning (caused by this round)
- **Element:** Needs you › question card › options table (T4120 "Raspberry Pi", T4170 "Rename them"), at 1440 and 1920
- **Evidence:** Confirmed
- **Problem:** `fit-content(40%)` sizes the label column to each card's longest label. In T4120 and T4170, "Raspberry Pi" and "Rename them" are about 260px from their descriptions. Each card also starts its descriptions at a different x, so the alignment the owner asked for holds inside a card but not down the page.
- **Principle:** Proximity: a label and its explanation read as one unit [SEC-2]; shared edges [SCR-4]
- **Fix:** Stack each option: bold label on the first line and the --text-2 description on the line below, both starting at the same 44px indent. That gives one left edge across all cards and no gap. If two columns stay, fix the label column at 16rem on every card instead of fit-content(40%).

### R5 · 2 Minor · Wide windows leave large empty side margins around one 880px queue (caused by this round)
- **Element:** Needs you › page layout at desktop-fhd 1920×1080 and desktop-qhd 2560×1440
- **Evidence:** Confirmed
- **Problem:** At QHD the queue column is 880px with about 300px of blank space on each side, and Decide, Your to-dos and Stopped are pushed far below the fold. The owner has already asked for a grid when content leaves white space at the side.
- **Principle:** Owner lesson L3: lay the set out as a grid of columns when it would leave white space at the side (LESSONS.md L3); large displays show more with fewer levels [HIG-MACOS]
- **Fix:** When the page container is ≥ 1600px, use three columns: Agents waiting (minmax(560px, 880px)), then a 360px column with Decide, Your to-dos and Stopped, then the 300px Today and quiet lists. Below 1600, keep today's two columns.

### R6 · 2 Minor · The sidebar count for Needs you follows the page filter and leaves out non-agent items (caused by this round)
- **Element:** Sidebar › Needs you count; Header › project filter; empty state
- **Evidence:** Confirmed
- **Problem:** Picking taskboard-mobile in the filter changed the sidebar badge from 8 to 3, though 8 agents still wait. In the Nothing waiting state the badge is blank while two to-dos still need the user. The same fact shows two different numbers.
- **Principle:** One fact, one place, and copies that can't disagree [SEC-7]; visibility of system status [NNG-H1]
- **Fix:** Make the sidebar count ignore the page filter. Count everything on the page that needs the user (agents + Decide + to-dos + Stopped), or label it clearly. For example, show 8 in --warn for agents and a muted "+8" for the rest. Show the filtered count only in the page header ("3 of 8 agents waiting").

### R7 · 2 Minor · Send stays disabled on a two-question card with no reason given (caused by this round)
- **Element:** Needs you › T4133 "Map two Jira statuses" › Send, and T4140 multi-select Send
- **Evidence:** Confirmed
- **Problem:** After picking "Stopped" for the second question, Send stayed dimmed. Nothing says the first question also needs an answer, or that T4140 needs at least one box ticked.
- **Principle:** Help users recognise errors and prevent them; state constraints before the action [NNG-H5] [NNG-H9]
- **Fix:** Next to the disabled Send, show a 12px --muted hint that updates: "Answer both questions to send", "1 of 2 answered", or "Pick at least one page". Or keep Send enabled, and on click scroll to and outline the unanswered question with the text "Pick one for “In QA”".

### R8 · 2 Minor · Every option is its own Tab stop, so a card with options takes 6–9 Tabs to get past (caused by this round)
- **Element:** Needs you › question card › options (role=radiogroup and role=group), keyboard
- **Evidence:** Confirmed
- **Problem:** `inspect` counts 122 tab stops on the Many view. Each radio in the T4133 radiogroups is a separate Tab stop, and so is each single-pick button. Arrow keys also move between the two radiogroups as if they were one list. Keyboard users have to Tab through every option to reach the next card.
- **Principle:** Arrow keys move inside groups, and each group takes one tab stop [MS-KBD]; radio groups as one stop [WCAG-2.1.1]
- **Fix:** Use a roving tabindex per options group: only the checked option (or the first) has tabindex=0, ↑↓ move within that group and stop at its ends, and Tab goes to the group's Send or to the next card. Keep 1–9 as the shortcut.

### R9 · 2 Minor · "Show 6 more" drops keyboard focus to the page body (caused by this round)
- **Element:** Quiet lists › Handled for you › Show 6 more, macbook 1440×900
- **Evidence:** Confirmed
- **Problem:** After clicking "Show 6 more", the button removes itself, and `activeElement` becomes nothing (body). A keyboard user is sent back to the top of the tab order.
- **Principle:** Focus order: focus stays at a meaningful place after content changes [WCAG-2.4.3]
- **Fix:** After inserting the 6 rows, move focus to the first new row's "Pull back" button (T4095), or replace the button with "Show fewer" in the same place and keep focus on it.

### R10 · 2 Minor · Handled for you shows the answer but not the question (caused by this round)
- **Element:** Quiet lists › Handled for you rows, e.g. "T4119 Answered: Retry once"
- **Evidence:** Confirmed
- **Problem:** Each row shows only an ID and the answer. The task title ("Retry the failed notarisation once") is only in a hover tooltip. To decide whether to Pull back, the user has to recall what T4119 was.
- **Principle:** Recognition rather than recall [NNG-H6]; hover is never the only path to information [desktop:HIG-POINTER]
- **Fix:** Show the title as the row's first line in --text-2, with "Answered: Retry once" under it at 12px in --muted. Drop the title tooltip.

### R11 · 2 Minor · While the board is down, the options fade to 45% opacity and are hard to read (caused by this round)
- **Element:** Needs you › question cards › options in the Board down state, 1440×900 dark
- **Evidence:** Confirmed
- **Problem:** `opacity: .45` on every choice makes the labels and descriptions faint. Answering is blocked, but reading and deciding isn't, and the banner says "nothing you see is lost". Disabled text is exempt from 1.4.3, but this is the content the user needs to read.
- **Principle:** Keep content legible when only the action is unavailable [NNG-H1]; contrast intent of [WCAG-1.4.3]
- **Fix:** Leave the label and description at full colour. Dim only the key box and radio or checkbox (border at --border-2), set cursor: not-allowed, and add one muted line above the options: "You can answer when the board is back".

### R12 · 1 Cosmetic · Ideas rows don't line up: the pills have different widths (caused by this round)
- **Element:** Quiet lists › Ideas waiting, 300px side column at 1440 and 1920
- **Evidence:** Confirmed
- **Problem:** "Asks you" is wider than "Ready", so I301's ID and title start further right than I298's and I290's. Titles wrap into a narrow ragged column, which is the same misalignment the owner disliked in the option buttons.
- **Principle:** Shared edges [SCR-4]
- **Fix:** Give the pill a fixed 64px slot, or move it to the end of the row next to the age, so ID and title start on one edge. In the side column, wrap the title under the ID.

### R13 · 1 Cosmetic · Icons stay at 16px at 200% text (caused by this round)
- **Element:** Needs you › fold chevrons, More "•••", Later caret, at 900×560 and 200% text
- **Evidence:** Confirmed
- **Problem:** Text doubles but `svg.i` stays 16px and `.ib` stays 28px. The "•••" More button looks like a speck beside 26px text and is easy to miss.
- **Principle:** Resize text keeps controls usable [WCAG-1.4.4]; visual balance [SCR-3]
- **Fix:** Size icons in em (`svg.i { width: 1.15em; height: 1.15em }`) and `.ib`/`.fold` in em (2.15em), with a 28px minimum.

## What works

- The orange is gone: neutral --card surfaces, and `inspect` found no text-contrast failures in dark or light at any size I measured. Options read as one aligned table, long labels wrap instead of being cut off, and the option list is no longer repeated above the buttons.
- The visual weight is right: on the no-option card, Open new terminal is the primary button; on cards with options it drops to ghost. The 21h age is the only warm accent on the card, and the queue clearly leads the page when blurred.
- The keyboard model is solid: ↑↓ move the current card, ←→ fold and unfold, Shift+F10 opens More, Esc returns focus to the opener, and every menu's arrow keys work. Answering moves to the next card, and Undo puts the card back and focuses it.
- A goal's questions sit indented under the goal heading, as LESSONS L1 asks; the project filter is a pop-up menu that is hidden when only one item waits, as L2 and L3 ask; the states (one, empty, loading, down) each have a designed way forward.

## Not checked

- Real GPUI rendering, the Atkinson Hyperlegible Next and JetBrains Mono fonts, and macOS window behaviour: the canvas is an HTML stand-in.
- Whether Undo can really take back an answer already sent to an agent: in the prototype, sending and Undo are faked.
- Screen reader (VoiceOver) output, including whether the toast's role=status is announced and how the radiogroups read.
- Presets laptop-hd 1366×768, laptop-125 1536×864, snap-half 960×1080 and browser 1280×720: I listed their sizes but didn't inspect each one. The 900×560 minimum and 1440 both stack or split the same way, so they are probably covered, but that isn't confirmed.
- 200% text measured only at 900×560 light; light mode only at 1440 and 900; the Several waiting (3) state not viewed.
- Whether this design's colours match theme.rs (that is theme-review's job), and today's home.rs / view.rs / groups.rs, so I couldn't confirm which findings were already there; I marked them as this round's because the whole page layout is new.
- Motion and reduced-motion; the Later "After a goal" and "Waiting on someone" submenus beyond opening; Pull back; and the Decide, to-do and Stopped row bodies (textareas, Approve with notes), which I didn't drive.
- One reviewer finds only some of the problems; a second reviewer or a usability test with the owner answering a real morning's queue will find more [NNG-HE].
