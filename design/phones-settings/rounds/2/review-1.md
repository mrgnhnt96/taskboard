## Verdict

This is the macOS Settings window (pointer and keyboard), section Phones, round 2. I drove the local canvas build with real mouse and keys at 900×680, 1200×900 and 720×460, and inspected some states at 1000×460, at 200% text and in light and dark. I also read the source, the contract and the updated HANDOFF.md. Blurred, the screen reads as organised: a quiet sidebar, then phone access, paired phones and access away from home, with the pairing panel drawing the eye when it is open. The round does what was asked. The local network comes first, Tailscale appears only in the last card, and pairing worked with Tailscale missing. Counts: 0 catastrophe, 0 major, 5 minor, 4 cosmetic. The top problem is that turning phone access off also switches off access away from home. Only a screen reader is told, and it stays off when phone access comes back.

## Findings

### R1 · 2 Minor · Turning phone access off loses the away setting without a visible word
- **Element:** Phones › Phone access › Off/On switch and Access away from home card, with away on; seen at 900×680, 720×460 and 1200×900
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With away access on, pressing Off (or an arrow key on the switch) also sets away access to Off. The only message is the screen-reader text "Phone access is off, and so is access away from home". Sighted users see a dimmed Off and "Needs phone access on." Turning phone access back on leaves away off, and the announcement is only "Phone access is on". Someone who switches access off and on again finds out when they are out and can't connect.
- **Principle:** Visibility of system status; user control and freedom [NNG-H1] [NNG-H3]
- **Fix:** The contract turns away off, so say so on screen. When away was on, change the card's line to "Turned off with phone access. Needs phone access on." After phone access comes back, show "This was turned off with phone access. Turn it on to reach this Mac from other networks." until the switch is used. Or have the app remember the choice and send away: true again once phone access is healthy.

### R2 · 2 Minor · No design for the network failing while a code or question is open
- **Element:** Phones › Paired phones › pairing panel (code, asking) together with firewall, no network or port in use; all sizes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The new network failures and the pairing panels are separate states, and neither the source nor HANDOFF.md says what happens when both are true. If Wi-Fi drops while a code is showing, the panel would still say "Waiting for a phone…" for a code no phone can use, or the builder has to guess.
- **Principle:** Visibility of system status; help users recover from errors [NNG-H1] [NNG-H9]
- **Fix:** Add a state for it and a line in HANDOFF.md. Keep the code panel and its end time, but replace "Waiting for a phone…" with a warning dot and "Phones can't reach this Mac. Fix the network above." Return to waiting when the network is healthy. For a phone that is asking, keep the number and Don't pair, and say what Confirm does while the network is down.

### R3 · 2 Minor · "Port in use" gives no way to fix it
- **Element:** Phones › Phone access › start-failed row; 1200×900
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The row says "Another app is using the port Taskboard needs." and offers only Try again. It doesn't name the port or the app, or say what to do first, so Try again fails until the user works it out. The firewall and no-network rows both give a next step.
- **Principle:** Help users recognize, diagnose and recover from errors; match with the real world [NNG-H9] [NNG-H2]
- **Fix:** Add the step: "Another app is using port 7421. Quit it, then try again.", with the real port number. Name the app if the board can find it. If the board can choose another port itself, do that and drop this row.

### R4 · 2 Minor · The turned-off Tailscale row would tell people to sign in
- **Element:** Access away from home › "Tailscale is turned off" row, HANDOFF.md line 47; no state on the canvas
- **Evidence:** Confirmed
- **Problem:** Caused by this round. HANDOFF.md adds a turned-off case with "the rest as signed out". The signed-out line is "Sign in to reach this Mac from other networks." Someone who is signed in but has Tailscale switched off would be told to do the wrong thing. The case isn't drawn, so nobody would see the mismatch before it is built.
- **Principle:** Help users recognize, diagnose and recover from errors [NNG-H9]
- **Fix:** Give it its own line: "Tailscale is turned off" / "Turn it on to reach this Mac from other networks. Phones on this network don't need it." Keep Check again and Open Tailscale. Add it as a state in config.json and screen.html.

### R5 · 2 Minor · At 200% text in the smallest window, the parts that matter start out of view
- **Element:** 720×460, 200% text, dark: firewall row, Tailscale missing row, and the asking panel
- **Evidence:** Confirmed
- **Problem:** Partly caused by this round (the firewall and Tailscale rows, and the check number that makes the asking panel taller); the scroll rule was already there. In firewall, only the top of the warning title shows, and its text and buttons are below the fold. In missing, the view shows the card's switch and none of the warning. In asking, "Pair iPhone Air?" is scrolled under the header while Confirm is in view, so the phone's name is hidden at the moment of approval. Everything can be reached by scrolling and no text is cut.
- **Principle:** Recognition rather than recall; visibility of system status [NNG-H6] [NNG-H1]
- **Fix:** When the target is taller than the view, scroll to the part that matters. For a warning, bring the warn row into view, not the whole card. For asking, align the panel's top so the name and question show first. At large text, put the Off/On switch under its words so the lines stop wrapping at about 190 px, and let the page's subtitle scroll away with the content.

### R6 · 1 Cosmetic · iPhone instructions show before Tailscale works on the Mac
- **Element:** Access away from home › line under the title, in missing, signed-out and failed
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With Tailscale missing, the card first says "Each iPhone needs Tailscale with the same account, and has to open Taskboard on this network once." and only then that the Mac doesn't have it. The later step reads first, and it adds two or three lines above the fix.
- **Principle:** Aesthetic and minimalist design; natural order [NNG-H8] [NNG-H2]
- **Fix:** In missing, signed-out and failed, keep the off line: "Reach this Mac from any other network, through Tailscale on the Mac and the iPhone." Show the iPhone steps only once Tailscale is connecting or connected.

### R7 · 1 Cosmetic · With no phones and a blocked network, pairing disappears
- **Element:** Phones › Paired phones section with no phones, in firewall, no network or port in use
- **Evidence:** Confirmed
- **Problem:** Caused by this round for the new network states. If the first turn-on meets the firewall, the whole Paired phones section is hidden. A first-time user sees a warning and the away switch, but nothing that says pairing is the next step. I read this in the source and HANDOFF.md; the dock's network states always have phones, so I didn't see it drawn.
- **Principle:** Visibility of system status; recognition rather than recall [NNG-H1] [NNG-H6]
- **Fix:** While phone access is on but not working, keep the section with "No phones paired yet" and a disabled Pair a phone, as the list with phones already does. Hide it only while phone access is off.

### R8 · 1 Cosmetic · Last round's R5: the key type is still jargon, and Confirm doesn't repeat the question
- **Element:** Phones › Paired phones › asking panel, "Secure Enclave key" and Confirm
- **Evidence:** Confirmed
- **Problem:** Already there. The matching six-digit number fixes the main part of last round's R5, because there is now something real to compare. What is left: "Secure Enclave key" gives most people nothing to decide on, and the title asks "Pair iPhone Air?" while the button says Confirm. The build task asks for the name and key type, so this needs the owner's decision.
- **Principle:** Match between the system and the real world; consistency [NNG-H2] [NNG-H4]
- **Fix:** Keep the key type on the quiet last line as it is now. Change the button to "Pair" so it answers the title and pairs with "Don't pair", if the owner agrees.

### R9 · 1 Cosmetic · Last round's R11: the QR code still outweighs the link in the unsigned build
- **Element:** Phones › Paired phones › code-dev panel; 900×680 dark
- **Evidence:** Confirmed
- **Problem:** Already there. The title and order now lead with the link and Copy link, but the 200 px white QR code is still the brightest thing in the panel, and a simulator has no use for it. The build task asks for the link beside the QR code, so this is the owner's decision too.
- **Principle:** The primary content draws the eye first [SCR-2] [NNG-H8]
- **Fix:** If the owner agrees, leave the QR code out of the unsigned build or put it behind "Show QR code". If it has to stay, make it smaller there, at no less than 3 px a module (171 px with its quiet zone), and keep the link first.

## What works

- The local network and Tailscale are independent. Pair a phone made a code with Tailscale missing, turning away on or off left the code open, and the pairing steps never mention Tailscale.
- The firewall, no-network and Tailscale rows each say what is wrong and put the fix in one primary button. The Tailscale rows add that phones on this network don't need it.
- The six-digit number is the biggest thing in the asking panel, and the text says to confirm only if the iPhone shows it too.
- In the states inspected, light and dark, no text failed contrast and no control was under 24 px. Off cancels starting, Esc closes the code and returns focus to Pair a phone, and waiting buttons keep focus.

## Not checked

- Real behaviour behind the stubs: the macOS firewall, network changes, Tailscale, the board, System Settings links and real pairing timing.
- VoiceOver output. I read the roles, names and live text in the source but heard none of it. Rows with a status role are shown and hidden by class, so check that each new state is announced once.
- T4602's updated detail, which wasn't given to me. I checked against the PHONE-API.md copy in the round's folder.
- The contract gives `why` as a sentence with no reason code, so the app can't yet choose between the firewall, network, port and Tailscale rows. HANDOFF.md says this and gives a fallback, so it isn't a finding, but those rows can't be built until the code exists.
- Scanning the QR code with an iPhone, and the iPhone side of pairing.
- Every state at every size, scheme and text size. I inspected a selection, and 200% text only at 720×460 in dark.
- Long phone names, two phones with the same name, long lists, motion and reduced motion.
- HANDOFF.md changed while I was reviewing. I judged the version that covers round 2.
- The other Settings sections, which aren't drawn, and how the owner hears that a phone is asking when Settings is closed, which HANDOFF.md lists as not designed.
- One reviewer finds only some of the problems. A second reviewer or a short usability test would find more.
