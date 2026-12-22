## Verdict

This is a macOS Settings window, reviewed from its canvas build and source with real mouse and keyboard input. I covered 900 × 680, 1200 × 900, 720 × 460 and 1000 × 460, plus dark and light, and 200% text at 720 × 460. Not every state was tried at every size.

First impression: organised and calm. Blurred, the pairing panel and its code draw the eye first, then the phone list, with a quiet sidebar. Text contrast passed at every view measured, and no control fell under 24 px.

There are 12 findings: 0 catastrophes, 3 major, 6 minor and 3 cosmetic. All are caused by this round. The most important is R1: removing a phone while access is off flips the page to "On / Connected", and it stays that way after Cancel. On a control that lets phones start work on this Mac, that readout has to be right. R2 (a double-click removes a phone) and R3 (Remove throws away a pairing request) are in the same remove flow. Fixing how Remove sits alongside the other states resolves R1 and R3.

## Findings

### R1 · 3 Major · Removing a phone while access is off or Tailscale is signed out shows access as On and Connected
- **Element:** Phones › Phone access card and Paired phones › Remove; states off-phones and signed-out, 900 × 680, dark
- **Evidence:** Confirmed
- **Problem:** Caused by this round. From "Off, phones paired", pressing Remove changes the switch to On and Tailscale to Connected. Cancel or Esc then leaves the page in the normal On state. From "Tailscale signed out", the same press replaces the warning and its Open Tailscale button with a green Connected. The user is told phones can reach this Mac when they can't, or believes that cancelling turned access on.
- **Principle:** Visibility of system status; a command must not change or misreport unrelated state [NNG-H1] [NNG-H3]
- **Fix:** Make the remove question a property of the phone's row, not a page state. Keep the access switch, the Tailscale row and the disabled Pair a phone button exactly as they were while asking, after Cancel, after removal and after a failed removal. Draw "removing" and "remove-failed" over off-phones and signed-out as well, so the build copies the right behaviour.

### R2 · 3 Major · A double-click on Remove removes the phone without the question being read
- **Element:** Phones › Paired phones › phone row › Remove, then the confirm row's Remove; 900 × 680
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The confirming Remove appears at the same point as the first one (both centred at 1093, 450), with the same size, label and style. One real double-click removed iPhone 13 mini. There is no undo, and getting the phone back means pairing it again with the phone in hand.
- **Principle:** Error prevention; destructive actions need a real confirmation or an undo [NNG-H5] [NNG-H3]
- **Fix:** Put Cancel at the right edge, where the first Remove was, and the confirming button to its left, labelled "Remove iPhone 13 mini" or "Remove phone". Also ignore clicks on the confirming button for about 500 ms after the row appears. Give it a filled red style so it reads as the final step.

### R3 · 3 Major · Pressing Remove on another phone silently throws away a pairing code or a waiting phone
- **Element:** Phones › Paired phones › pairing panel and the list below it; states code and asking, 900 × 680
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The list stays live under the pairing panel. Pressing Remove on a listed phone closes the panel, and Cancel returns to the plain list. A phone that was asking is neither confirmed nor refused, its badge disappears, and nothing says what happened. Someone clearing out an old phone while adding a new one has to start again.
- **Principle:** User control and freedom; in-app actions keep work in progress [NNG-H3] [NNG-H1]
- **Fix:** Let the two exist together: keep the panel and the sidebar badge while the remove question shows in its row. If the board can only handle one at a time, disable Remove while a phone is asking, and only close the pairing panel through Cancel, Don't pair, Confirm or expiry.

### R4 · 2 Minor · The refused message offers a retry that will fail the same way
- **Element:** Phones › Paired phones › "iPhone Air can't be paired"; state refused
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The reason given is "Its key isn't kept in the Secure Enclave", which most people can't interpret or act on. The highlighted button is Show a new code, but a new code doesn't change where that phone keeps its key, so the same phone will probably be refused again.
- **Principle:** Errors say what happened and what to do, in plain words [NNG-H9] [NNG-H2] [WCAG-3.3.3]
- **Fix:** Say what it means and what would help, for example: "This phone can't store its key securely, so this board won't accept it. Try a different iPhone." Make Close the default and offer "Pair a different phone" as the secondary button. If updating iOS or the app can fix it, name that step instead.

### R5 · 2 Minor · The pairing question gives little to check the phone against, and its button is vague
- **Element:** Phones › Paired phones › "Pair iPhone Air?"; state asking
- **Evidence:** Confirmed
- **Problem:** Caused by this round. This is the step that grants a phone the right to start work on the Mac. The user is told to confirm only if the phone is in their hands, but sees just a model-style name and "Secure Enclave key". Another person's iPhone Air would look identical, and the key line is jargon that doesn't help the decision. The button says Confirm while the title says Pair and the other button says Don't pair.
- **Principle:** Recognition rather than recall; match with the real world; consistent wording [NNG-H6] [NNG-H2] [NNG-H4]
- **Fix:** Show a short match code on both screens, for example "Check that the phone shows 482 913", in place of the key line. If the protocol can't do that, show the phone's own name and the time it asked. Show the key type only for a software key, where it is a warning. Rename Confirm to "Pair".

### R6 · 2 Minor · Keyboard focus is lost or lands on the wrong control after key steps
- **Element:** Phones › pairing question, just-paired row, Check again, Try again and removal; all sizes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. (1) The pairing question is marked as an alertdialog but doesn't take focus when it appears, and Esc does nothing in it although Esc closes the other panels. (2) After Confirm, focus lands on Remove iPhone Air, a destructive button. (3) Check again and the board's Try again drop focus to the page body while they work. (4) After a removal, focus jumps up to Pair a phone, not the next phone.
- **Principle:** Focus order, and initial focus never on a destructive action [WCAG-2.4.3] [MS-KBD] [desktop:APG-DIALOG]
- **Fix:** When the question appears while focus is in the pairing panel, move focus to Don't pair; otherwise announce it without moving focus, and use a labelled group, not alertdialog. Decide what Esc does there: either Don't pair or a visible note that an answer is needed. After pairing, focus Pair a phone. Keep busy buttons focusable with aria-disabled. After a removal, focus the next row's Remove, or Pair a phone when the list is empty.

### R7 · 2 Minor · Turning on can't be stopped with the mouse, and the switch doesn't say it is unavailable
- **Element:** Phones › Phone access › Off/On; state turning
- **Evidence:** Confirmed
- **Problem:** Caused by this round. While Tailscale connects, both options fade and ignore the mouse, but the left arrow key still turns access off, and neither option is exposed as disabled. The failure message says the wait can last 20 seconds, so a mouse user who changes their mind is stuck for that long. When turned on with the arrow key, the focus ring also stays on Off while On is selected.
- **Principle:** User control and freedom; name, role and state [NNG-H3] [WCAG-4.1.2]
- **Fix:** Keep the switch at full strength and usable during connecting, so Off cancels it. "Connecting…" in the Tailscale row already shows progress; add a small spinner there. Move focus with the selection on arrow keys.

### R8 · 2 Minor · What the iPhone needs before scanning is incomplete and easy to misread
- **Element:** Phones › Paired phones › pairing code instructions; state code
- **Evidence:** Confirmed
- **Problem:** Caused by this round. "The iPhone needs Tailscale on, in the same network as this Mac" can be read as the same Wi-Fi, which contradicts the page's promise of use away from the Mac. A first-time user also isn't told where to get Taskboard for the iPhone. If either is missing, the panel just keeps saying "Waiting for a phone…" until the code expires.
- **Principle:** Match with the real world; help in context; will users know this step is needed? [NNG-H2] [NNG-H10] [NNG-CW]
- **Fix:** Use two short steps: "1. On the iPhone, turn on Tailscale, signed in to the same Tailscale account as this Mac. 2. In Taskboard on the iPhone, scan this code." Adjust "account" if shared networks are supported. Add a "Get Taskboard for iPhone" link if there is a download page. Repeat the Tailscale check in the expired panel, since that is where a failed attempt ends.

### R9 · 2 Minor · No design for working or failing when making a code, confirming a phone or removing one
- **Element:** Phones › Pair a phone, Show a new code, Confirm and the confirming Remove
- **Evidence:** Confirmed
- **Problem:** Caused by this round. All four depend on the board answering, and the remove-failed state shows that it sometimes doesn't. Only removal has a failure state, and none of the four has a working state. A slow Confirm would look ignored and invite repeat clicks, and a failed one has no message.
- **Principle:** Visibility of system status; recover from errors [NNG-H1] [NNG-H9]
- **Fix:** Draw a busy version of each button ("Pairing…", "Removing…", "Making a code…") that ignores repeat presses. Add a red note inside the pairing panel in the style of the remove failure: "iPhone Air wasn't paired: the board didn't answer." with Try again. Do the same for a code that couldn't be made.

### R10 · 1 Cosmetic · The Tailscale timeout offers only Try again
- **Element:** Phones › Phone access › "Phones can't reach this Mac"; state failed
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The row says Tailscale didn't answer within 20 seconds, then offers only the same attempt. If it keeps failing, the user has no next step, unlike the missing and signed-out rows.
- **Principle:** Help users recover from errors [NNG-H9]
- **Fix:** Add an "Open Tailscale" button beside Try again and change the text to "Tailscale didn't answer. Check that it's running, then try again."

### R11 · 1 Cosmetic · The unsigned-build panel leads with a code that its simulators can't scan
- **Element:** Phones › Paired phones › "Open this link in Taskboard on a simulator"; state code-dev
- **Evidence:** Likely
- **Problem:** Caused by this round. The title says to open a link, but the largest and brightest thing in the panel is a QR code. A simulator has no usable camera and the link points at localhost, so the code is only a distraction from Copy link. At 720 × 460 with 200% text it also pushes the link out of view.
- **Principle:** Every element earns its place [NNG-H8] [SCR-5]
- **Fix:** Drop the QR code in this state and lead with the link and Copy link.

### R12 · 1 Cosmetic · The Phones sidebar icon looks like a missing character
- **Element:** Phones › sidebar › Phones icon; all sizes, both schemes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The ▯ glyph renders as a tiny empty rectangle, the same shape systems use for a character they can't display. It is also smaller than most of its neighbours.
- **Principle:** Familiar icons; consistency [NNG-H2] [NNG-H4]
- **Fix:** Use the phone outline already drawn for the list rows, at about 13–15 px, in the same muted and accent colours.

## What works

- The order follows the task: access first, then the Tailscale state, then pairing and the list. The pairing panel is the one strong area when it is open.
- The Tailscale missing and signed-out rows say what is wrong and why it matters, with one clear highlighted action and Check again beside it.
- The remove question names the phone, says what it loses and how to get it back, and focus starts on Cancel. The failure note plainly says the phone still has access.
- At 720 × 460 and 1000 × 460 the pairing panel scrolls fully into view, with the whole code visible at normal text size. The code stays dark on white in both schemes.
- The page keeps to the project lessons that apply: group labels sit above their members, and it uses no tabs or growing segmented controls.

## Not checked

- Real pairing: whether an iPhone camera reads the code at this size, and what the phone shows while it waits. The iPhone side isn't part of this design.
- How the user learns that a phone is asking when Settings is closed or another section is open. Only the sidebar badge inside Settings is drawn, so any notification or main-window signal needs deciding.
- VoiceOver output, macOS Increase Contrast and Reduce Motion, and the native accessibility tree. The canvas markup only suggests these.
- Real Tailscale and board behaviour, including the links that open Tailscale or its download page. The canvas shows a message in their place.
- Copying the pairing link to the clipboard. The button's feedback was seen, not the clipboard contents.
- Every state at every size. 720 × 460 was checked with code, asking, signed-out and removing, 1000 × 460 with code, and 1200 × 900 with just paired. 200% text was checked only at 720 × 460 with code-dev and asking. The loading state was read in source and not viewed.
- A long list of phones, very long phone names, two phones with the same name, two phones asking at once, and how a phone connected right now is shown. None is drawn.
- Whether the parts match the app's existing settings exactly. I didn't compare them with the running app, and component reuse belongs to the theme review.
- The other sidebar sections, which aren't drawn. I saw no problems outside the scope.
- One reviewer finds only some of the problems. A second reviewer, or watching someone pair a phone for the first time, would find more.
