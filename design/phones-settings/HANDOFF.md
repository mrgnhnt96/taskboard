# Build Phones in the Mac app's settings

Approved by Morgan on Dec 22, 2026. Design: https://claude.ai/artifact/XDkE55T8Zu3tyFH6c754M8.
The source is `screen.html` and `theme.css` beside this file. For looks and words, the source wins.
App code today: `crates/taskboard-app/src/settings.rs`. Phones is a new section in the sidebar, after Accounts. Phone names,
addresses, codes and times are samples.

There is no `spec.json` for this flow: check against the source and the artifact. The `data-uh` names in the source are the anchors.

## Reuse
- The settings card, row, Off/On switch, warn row, buttons and sidebar row as they are.
- The pairing panel is the GitHub sign-in panel (`github_code`) with a QR code in place of the typed code.
- The remove question replaces the phone's own row. No dialog.
- New: a filled red button for the last step of removing (`down` fill, `on-status` text).
- New: the QR code. 164 px square, radius 9, always black on white with its quiet zone, in dark mode too.

## Phone access
- Off until Morgan turns it on. While it is off there is no Tailscale row.
- The switch works while it connects, so Off cancels.
- Turning it on shows "Connecting…", then the address with a green dot and "Connected". After 20 seconds with no answer: "Phones can't reach this Mac", with Open Tailscale and Try again.
- The switch says what Morgan chose, not whether it works. With Tailscale missing or signed out it stays On, the warn row says why, and phones connect once Tailscale is back.
- Check Tailscale again by itself while the page is open and when the window comes to the front. Check again is for the impatient.
- Tailscale installed but turned off uses the signed-out row with the title "Tailscale is turned off" and the same buttons.
- An unsigned build says only simulators on this Mac can connect, and shows the link with Copy link first and the QR code beside it. A released build shows the code alone.

## Pairing
- Pair a phone is disabled while access is off or not working, and gone while a pairing panel is open.
- The panel goes above the list. When it opens or changes, scroll all of it into view: at 720 × 460 it starts below the fold.
- One code at a time. It works once and ends at the time shown. An ended code is taken off the screen, not greyed out.
- The code keeps running when Morgan opens another section. When a phone asks, the count on Phones in the sidebar shows 1.
- Asking: name, when it asked, kind of key, Don't pair, Confirm. If focus was in the code panel it moves to Don't pair, never to Confirm. Otherwise announce the question and leave focus alone.
- The kind of key is the phone's own word. Don't call it verified.
- A signed build refuses a software key: "can't be paired", with Close and Pair a different phone.
- If the pairing contract gains a code to compare on both screens, it goes on the last line, before the kind of key.
- After Confirm the phone is first in the list with "Paired 3:06 PM", until it is first seen.
- Esc is Cancel, or Don't pair when a phone is asking. After any of these, and after Confirm, focus goes to Pair a phone.
- Buttons that wait on the board say so (Making a code…, Pairing…, Removing…, Checking…), keep focus and ignore more presses. If the board doesn't answer, show the red note from "No code made" or "Pairing didn't work".
- The length of the code and the exact link come from the pairing contract in T4598, not from this design.

## Paired phones
- Newest pairing first. "Last seen 2:41 PM" today, "Last seen Dec 3, 9:14 AM" before that. 12-hour times.
- Two phones with the same name each add when they were paired: "Last seen 2:41 PM · Paired Dec 3".
- With access off, the list stays and phones can still be removed. The line under Phone access says they can't connect.
- With no phones and access off or not working, the whole section is hidden.
- Remove asks in the row and changes nothing else: the switch, the Tailscale row and any pairing panel stay as they are.
- Cancel sits where Remove was, and Remove phone ignores clicks for the first 500 ms, so a double-click removes nothing.
- Focus starts on Cancel; Esc cancels and goes back to that phone's Remove. After a removal, focus goes to the next phone's Remove.
- Removing cuts the phone's open connections at once. If the board doesn't answer, the row stays and the note under it says the phone still has access.

## Layout
- Window 720 × 460 at least. Text lines stop at 34rem; cards fill the width.
- When a row runs out of width its buttons wrap under the words, on the right. In the pairing panel the words wrap under the QR code.
- Check at 720 × 460, 900 × 680 and 200% text, light and dark, with VoiceOver: a new state is announced once.

## Not designed
- How Morgan hears that a phone is asking when Settings is closed. The count only shows inside Settings.
