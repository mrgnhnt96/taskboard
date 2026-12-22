# Build Phones in the Mac app's settings

Round 2, Dec 22, 2026: the local network comes first and Tailscale is optional. Approved by Morgan on Dec 22, 2026 (artifact version 1797955742-a676). Design: https://claude.ai/artifact/XDkE55T8Zu3tyFH6c754M8.
The source is `screen.html` and `theme.css` beside this file. For looks and words, the source wins.
App code today: `crates/taskboard-app/src/settings.rs`. Phones is a new section in the sidebar, after Accounts. Phone names,
addresses, codes and times are samples. The contract is `docs/PHONE-API.md` on main; where the two disagree on data, the contract wins.

The spec is `screen.html`: this flow has no `spec.json`. Check against the source and the artifact. The `data-uh` names in the source are the anchors.

## Reuse
- The settings card, row, Off/On switch, warn row, buttons and sidebar row as they are.
- The pairing panel is the GitHub sign-in panel (`github_code`) with a QR code in place of the typed code.
- The remove question replaces the phone's own row. No dialog.
- New: a filled red button for the last step of removing (`down` fill, `on-status` text).
- New: the QR code. 200 px square, radius 9, always black on white with its quiet zone, in dark mode too. The sample is a full-length link (190 characters, 49 modules). A longer Mac name adds modules: keep each at least 3 px.

## Phone access
The first card. It is about the local network only and never mentions Tailscale.
- Off until Morgan turns it on. While it is off the card is only its switch row.
- The switch works while it starts, so Off cancels. It says what Morgan chose, not whether it works.
- `GET /phones` gives the row under the switch:

| `state` | Row | Buttons |
|---|---|---|
| waiting for the answer | Starting… | |
| `healthy` | This network, the address from `url` without scheme or port, green dot, "Phones can connect" | |
| `down`, firewall | Phones can't reach this Mac on this network | Check again, Open Firewall Settings |
| `down`, no network | This Mac isn't on a network | Check again, Open Network Settings |
| `down`, port in use | Phones can't reach this Mac on this network, "Another app is using port 7421. Quit it, then try again." with the real port | Try again |
| `down`, anything else | Phones can't reach this Mac on this network, with `why` under it | Try again |

- Check again by itself while the page is open and when the window comes to the front. The button is for the impatient.
- An unsigned build shows "Not used" with "only simulators on this Mac can connect". It pairs with the link: Copy link first, the QR code beside it. A released build shows the code alone.
- Turning phone access off turns access away from home off too. Turning it back on leaves away off. If away was on, its card says so until its switch is used: "Turned off with phone access. Needs phone access on.", then "Turned off with phone access. Turn it on again to reach this Mac from any other network." Say it in the announcement too. The app keeps this itself; the contract doesn't.

## Access away from home
The last card, under the paired phones. Tailscale appears here and nowhere else.
- Off by default. Nothing in this card changes phone access, Pair a phone or a pairing panel.
- The switch shows but is disabled while phone access is off ("Needs phone access on.") and in an unsigned build ("Needs a signed build."). `POST /phones {away: true}` is 409 in both.
- `away` in `GET /phones` gives the row under the switch:

| `away.state` | Row | Buttons |
|---|---|---|
| waiting for the answer | Connecting… | |
| `healthy` | Tailscale, the host from `away.url`, green dot, "Connected" | |
| `down`, not installed | Tailscale isn't on this Mac | Check again, Get Tailscale |
| `down`, signed out | Tailscale is signed out | Check again, Open Tailscale |
| `down`, turned off | Tailscale is turned off, "Turn it on to reach this Mac from other networks." | Check again, Open Tailscale |
| `down`, no answer after 20 seconds | Tailscale isn't answering | Open Tailscale, Try again |
| on, but the Mac has no network | Waiting for a network | |

- With Tailscale missing or signed out the switch stays On, and it connects by itself once Tailscale is back.
- The line under the title gives the iPhone's steps only while Tailscale is connecting, connected or waiting for a network. Otherwise it says what the setting does.
- When it turns on or its row changes after a press, scroll the whole card into view, or the warn row when the card is taller than the page.
- Paired phones learn the Tailscale address over the connection they already have, so there is no second pairing. That is why each phone has to open Taskboard on this network once.

## Missing from the contract
`why` is a sentence, and `state` is only `down`. The app needs the reason as a code to pick the title and the buttons: firewall, no network or port in use for `state`; not installed, signed out, turned off or no answer for `away.state`. Don't match on the sentence. Until the code exists, show `why` with Try again alone.

## Pairing
- Pair a phone is disabled while phone access is off or not working, whatever Tailscale is doing, and gone while a pairing panel is open.
- The panel goes above the list. When it opens or changes, scroll all of it into view: at 720 × 460 it starts below the fold. When it is taller than the page, show its top, so the question is seen before the buttons.
- The panel says the iPhone has to be on the same network. It never mentions Tailscale.
- One code at a time. It works once, for 5 minutes, and ends at the time shown. An ended code is taken off the screen, not greyed out.
- The code keeps running when Morgan opens another section. When a phone asks, the count on Phones in the sidebar shows 1.
- Asking: name, the six-digit `check` number, when the question ends, kind of key, Don't pair, Confirm. Show the number as two groups of three; VoiceOver reads it digit by digit. If focus was in the code panel it moves to Don't pair, never to Confirm. When the panel is taller than the page it moves to the panel itself. Otherwise announce the question and leave focus alone.
- The kind of key is the phone's own word. Don't call it verified.
- A signed build refuses a software key: "can't be paired", with Close and Pair a different phone.
- Not confirmed within 5 minutes (`expires_at`): "iPhone Air wasn't confirmed by 3:11 PM", with a way to show a new code.
- The network can fail while a panel is open. The panel stays, and the Phone access card shows the reason and the fix:
  - Code: the same code and end time, with a warning dot and "Phones can't reach this Mac right now" in place of "Waiting for a phone…". It goes back to waiting when `state` is `healthy`.
  - Asking: the number, Don't pair and Confirm all stay, with "You can confirm now. Pairing finishes when the iPhone reaches this Mac again." The contract allows Confirm until `expires_at`, and the phone asks again with the same code until then.
- An ended code also says what to check on the iPhone: the same network, and Local Network turned on for Taskboard.
- After Confirm the phone is first in the list with "Paired 3:06 PM", until it is first seen.
- Esc is Cancel, or Don't pair when a phone is asking. After any of these, and after Confirm, focus goes to Pair a phone.
- Buttons that wait on the board say so (Making a code…, Pairing…, Removing…, Checking…), keep focus and ignore more presses. If the board doesn't answer, show the red note from "No code made" or "Pairing didn't work".
- The link is `taskboard-pair://v1?…` from the contract. In the unsigned build it stays on one line and is cut with an ellipsis; Copy link copies all of it.

## Paired phones
- Newest pairing first. "Last seen 2:41 PM" today, "Last seen Dec 3, 9:14 AM" before that. 12-hour times.
- Two phones with the same name each add when they were paired: "Last seen 2:41 PM · Paired Dec 3".
- With access off, the list stays and phones can still be removed. The line under Phone access says they can't connect.
- With no phones and access off, the whole section is hidden. With access on but starting or not working, it says "No phones paired yet" with Pair a phone disabled.
- Remove asks in the row and changes nothing else: both switches, their rows and any pairing panel stay as they are.
- Cancel sits where Remove was, and Remove phone ignores clicks for the first 500 ms, so a double-click removes nothing.
- Focus starts on Cancel; Esc cancels and goes back to that phone's Remove. After a removal, focus goes to the next phone's Remove.
- Removing cuts the phone's open connections at once. If the board doesn't answer, the row stays and the note under it says the phone still has access.

## Layout
- Window 720 × 460 at least. Text lines stop at 34rem; cards fill the width.
- When a row runs out of width its buttons wrap under the words, on the right. A switch does the same once its words would get less than 14rem. In the pairing panel the words wrap under the QR code.
- Check at 720 × 460, 900 × 680 and 200% text, light and dark, with VoiceOver: a new state is announced once.

## Not designed
- How Morgan hears that a phone is asking when Settings is closed. The count only shows inside Settings.
