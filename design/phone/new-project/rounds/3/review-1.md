## Verdict

iOS phone app, reviewed on the running canvas with real clicks, keys and wheel. I saw New task and New prompt at 375 × 667, 393 × 852 and 430 × 932, New task at 320 × 568, some screens in landscape, and some at 200% text and in dark mode. First impression: the composers read as organised. The writing card dominates, the options sit quietly below it, and one filled button closes the screen. Attaching from paste, photos, camera and files works from start to finish, and so does planning a goal or a task. There are 10 findings, all caused by this round: 0 catastrophe, 2 major, 5 minor and 3 cosmetic. The top problem is Cancel while a prompt is sending. It opens "Keep this draft?", but the send carries on behind the question, so Claude can start planning a prompt you were trying to stop.

## Findings

### R1 · 3 Major · Cancel during sending doesn't stop the send (caused by this round)
- **Element:** New prompt › top bar › Cancel, while the bottom bar says "Sending 1 of 2"; 393 × 852, light, attached
- **Evidence:** Confirmed
- **Problem:** Tapping Cancel opens "Keep this draft?", but the send keeps running behind the sheet. After closing the question and waiting about 2.5 seconds, the app had moved to the Plan screen with the prompt sent. With "Run it as soon as it's planned" on, the work could go further still. Choosing "Delete it" before the send ends does stop it. The other composers use the same sending step, but I only tested this on New prompt.
- **Principle:** User control and freedom; visibility of system status [NNG-H3] [NNG-H1]
- **Fix:** Make Cancel do what Stop does first: end the send as soon as it is tapped, then ask "Keep this draft?". If the question is closed, return to the composer with the draft and the Plan button, not sending.

### R2 · 3 Major · Removing a second attachment loses the first for good (caused by this round)
- **Element:** All composers › writing card › attachment tiles › × and the "removed. Undo" note; tested on New prompt, 393 × 852, light, attached
- **Evidence:** Confirmed
- **Problem:** I removed Screenshot 4, then volume-log.txt. Only the second one could be undone, and Screenshot 4 was gone. The × buttons sit in a row, so removing two is common, and a camera photo may not be saved anywhere else. It also breaks the theme's own rule that several removals can be undone in turn. After Undo, focus goes to the Attach button and not to the tile that came back.
- **Principle:** User control and freedom, two deletes in a row can both be undone; focus order [NNG-H3] [WCAG-2.4.3]
- **Fix:** Keep a list of removals in place of the single record. Undo restores the latest one to its old position, then the note shows the one before it ("Screenshot 4 removed. Undo"). Move focus to the restored tile.

### R3 · 2 Minor · "Task or goal" doesn't say that Claude decides (caused by this round)
- **Element:** New prompt › options › "Task or goal / One task / A goal" pills; all sizes
- **Evidence:** Confirmed
- **Problem:** The pills have no visible heading; "Plan it as" exists only for screen readers. The selected first pill reads like a name for the other two, not a third choice, so nothing on screen says that Claude will pick. People may think they still have to choose.
- **Principle:** Match between the system and the real world; the label should tie to the result [NNG-H2] [NNG-CW]
- **Fix:** Rename the first pill to "Claude decides" and keep "One task" and "A goal". The row then explains itself without a heading. Check that it still fits at 320 wide.

### R4 · 2 Minor · A prompt with only a picture has no Plan button and no reason (caused by this round)
- **Element:** New prompt › bottom bar, with something attached and no words; 393 × 852
- **Evidence:** Confirmed
- **Problem:** After attaching a screenshot with no text, the only main button is "Speak your prompt". Plan is missing, and nothing says that words are needed. Someone who starts with the picture can't tell whether the attachment counted or how to go on.
- **Principle:** Visibility of system status; error prevention [NNG-H1] [NNG-H5]
- **Fix:** Once anything is attached, show the normal bar: Attach, Dictate and Plan. Either let Plan work from the picture alone, or on tap focus the field and say "Say what you want done with the picture".

### R5 · 2 Minor · "Plan it as one task" replaces a ready plan with no way back (caused by this round)
- **Element:** Plan › More › "Plan it as one task" / "Plan it as a goal"; 393 × 852
- **Evidence:** Confirmed
- **Problem:** One tap throws away the finished plan and starts a new one. There is no question and no Undo, although "Drop the task" on the same sheet does have Undo. If the new plan is worse, the old one is gone, and planning again may give a different result.
- **Principle:** User control and freedom; error prevention [NNG-H3] [NNG-H5]
- **Fix:** Keep the old plan until the new one is run or edited. Show the usual note, "Planning it as one task. Undo", and have Undo bring back the earlier plan. Once the new plan is ready, offer "Go back to the goal plan" in More.

### R6 · 2 Minor · Edit takes a planned task out of Goals (caused by this round)
- **Element:** Plan (one task) › Edit, then New task › Cancel › Keep it; 393 × 852
- **Evidence:** Confirmed
- **Problem:** Edit turns the planned task into a New task draft. If you then cancel and keep it, Goals shows no trace of it; it exists only as a Draft mark in the New menu. The estimate and your original words don't come along. People expect Edit to change something in place, so this looks like a lost plan.
- **Principle:** User control and freedom; consistency and standards [NNG-H3] [NNG-H4]
- **Fix:** Leave the planned task where it is until the edited one is saved or started. Cancel in the editor returns to the unchanged plan. Keep the estimate and "Your words" with the task while it is edited.

### R7 · 2 Minor · Tiles and options look usable while sending but do nothing (caused by this round)
- **Element:** New prompt › writing card, pills, project row and the "Prompt" kind button during "Sending 1 of 2"; 393 × 852
- **Evidence:** Confirmed
- **Problem:** The card, tiles, pills and switches are switched off during the send but look exactly the same. A real click on a tile's × did nothing. Someone who spots a wrong picture mid-send will tap ×, see no response, and may believe it was removed.
- **Principle:** Visibility of system status; disabled controls look disabled [NNG-H1]
- **Fix:** While sending, hide the × on each tile, show the options in the disabled colour, and mark the tile being sent. Leave only Stop and Cancel looking active.

### R8 · 1 Cosmetic · The focus outline touches the attachment tiles (caused by this round)
- **Element:** New prompt and New task › writing card with the field focused and the keyboard up; seen at 393 × 852 and 852 × 393
- **Evidence:** Confirmed
- **Problem:** The blue outline of the focused field runs straight along the top edge of the tiles with no gap. The tiles look cut off, and the outline looks like part of them.
- **Principle:** Group by space [SEC-2]
- **Fix:** Add top padding of var(--space-related) to the attachment area so the tiles clear the outline.

### R9 · 1 Cosmetic · Attaching while typing scrolls the text out of view (caused by this round)
- **Element:** New task › Attach › Paste the copied picture, with the keyboard up; 375 × 667, long text, six attachments
- **Evidence:** Confirmed
- **Problem:** After pasting, the card scrolls 352 px to show the new tile while the cursor stays in Title. The field you are typing in is now off screen with the keyboard still up. It only shows with long text or many attachments.
- **Principle:** The focused field stays visible with the keyboard up [mobile:HIG-KEYBOARD]
- **Fix:** When the keyboard is up, keep the cursor's line in view and let the count badge confirm the new attachment. Scroll to the new tile only when the keyboard is down.

### R10 · 1 Cosmetic · The 50 MB limit appears only after a file is refused (caused by this round)
- **Element:** Attach sheet › Files; 393 × 852
- **Evidence:** Confirmed
- **Problem:** Nothing mentions a size limit until you pick a file that is too big. The message that follows is clear and offers "Pick another", so the cost is one wasted try.
- **Principle:** State constraints before the user acts [NNG-H5]
- **Fix:** Show the limit as quiet text on the Files row: "Files · up to 50 MB". The row is the right place because iOS draws the picker itself.

## What works

- One writing card holds the words and what's attached to them, and one Attach button covers paste, photos, camera and files. The layout stays the same across the composers I viewed.
- Errors are specific and keep your work: "Not sent" and "Not started" each say why and offer the same action again, and the words and attachments are still there.
- Progress is easy to follow, from "Sending 1 of 2" to "Reading 1 picture and 1 file" to the finished plan, and the plan shows your words and attachments at the end.
- Each bottom bar has one filled button, and it keeps its place from 320 to 430 wide. The measurements I ran found no text contrast failures in light or dark.

## Not checked

- A real clipboard paste, the real iOS photo, camera and file pickers, Face ID, network speed and file upload. The prototype fakes these.
- VoiceOver output, spoken status messages, real devices, haptics, dictation and motion.
- Landscape through the canvas's own rotate control for Medium and Large. My landscape frames were resized by hand, and some kept portrait screen insets, so I did not rate the status bar overlapping scrolled text there. Large landscape was not opened.
- Landscape at 200% text: Plan and the options come into view only after scrolling to the end of New prompt. I did not test this with the keyboard up or on every screen.
- Stop during sending, and Cancel during sending on New task, New idea and New backlog item.
- The loading, Mac down and drafted states, and New idea in light mode. Dark mode was viewed only on New task and New backlog item, and measured on New prompt.
- Where focus lands after Edit on a planned task. It read as the page body right after the tap, and I did not check it again.
- The composition audit script and its blurred screenshot. Composition was judged from ordinary screenshots.
- Whether Claude picks task or goal well. Plans here are sample content.
- One reviewer finds only some of the problems. A second reviewer or a usability test will find more.
