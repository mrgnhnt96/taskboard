## Verdict

iOS, compact touch. Reviewed as a local canvas build driven with real clicks, keys and wheel, plus its code. Sizes: Small 375×667, Medium 393×852, Large 430×932, 667×375 landscape, 320 wide, 200% text, light and dark. Not every screen was seen at every size.

First impression: organised and calm. Each screen has one job, and the notification preview and picture grid lead the edit page.

The round answers both requests. Each notification names the project and the Mac on one line and shows the Mac's picture, and the nickname and picture are easy to set with a live preview.

There are 11 findings: 2 Major, 7 Minor and 2 Cosmetic. None is a Catastrophe. The top problem is that a long project name pushes the Mac's name off the notification, which is the one thing it was added to show. Second, One Mac has lost its work hours, Claude usage, Try again and Disconnect compared with the earlier design. All 11 findings are caused by this round. I saw no problems outside the scope.

## Findings

### R1 · 3 Major · A long project name cuts off the Mac's name
- **Element:** Lock screen › Notifications › project and Mac line, 'Long names' state, at 393×852 (87 px lost) and 375×667 (105 px lost)
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The line reads 'customer-checkout-web · Engi…'. The project comes first and the line cuts at the end, so the Mac's name is always what goes. A Mac with no picture then has nothing left to identify it, and that is the question the user asked. An un-nicknamed Mac with a long computer name is just as exposed.
- **Principle:** The information the user needs must be visible, not recalled or guessed [NNG-H6] [NNG-H1]
- **Fix:** Put the Mac first: 'Engineering laptop · customer-checko…'. Nicknames stop at 20 characters, so the Mac always fits and only the end of the project is lost. Shorten an un-nicknamed Mac's own name to 20 characters in alerts. Use the same order in the edit page's preview, and add a state with a long project and no picture.

### R2 · 3 Major · One Mac and Macs have lost sections and actions the earlier design has
- **Element:** One Mac › whole page, and Macs › rows, all sizes; worst in 'One Mac unreachable'
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Compared with design/phone/new-project, One Mac no longer has Work hours (Work tonight, Stop now), Claude usage or Disconnect. An unreachable Mac says 'No answer. It may be asleep or off.' with no Try again. Macs rows no longer warn when Claude's limit is nearly used. THEME.md also asks for Search on every page that isn't a form, and neither page has it. Built as drawn, people lose these features and hit a dead end when a Mac is down. If they were left out only to keep the prototype short, nothing says so.
- **Principle:** Offer a way to recover from an error, and keep the same screen consistent [NNG-H9] [NNG-H4]
- **Fix:** Start from the new-project version of both pages and add only the picture, nickname and Edit. Put back Try again on the 'Same network' row, Work hours, Claude usage, Disconnect, the limit line on Macs rows, and the round Search button at the bottom right. If they are left out on purpose, say in the design's notes that the earlier page still applies.

### R3 · 2 Minor · Two Macs can have the same nickname with no warning
- **Element:** Name and picture › Nickname › Save, then Macs list and lock screen, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I renamed Work to 'Personal' while the other Mac was already 'Personal'. It saved silently and the Macs list showed two rows called Personal. The rows don't show the computer's own name, so only the picture tells them apart.
- **Principle:** Prevent errors before they happen [NNG-H5]
- **Fix:** When the name matches another Mac's, show a line under the field: 'Mac Studio is already called Personal.' Leave Save available. While two names match, add the computer's own name to the Macs rows and the alerts, such as 'Personal (Mac Studio)'.

### R4 · 2 Minor · Cancel and Save scroll off the edit page in landscape and at 200% text
- **Element:** Name and picture › top bar, at 375×667 with 200% text and at a short landscape height (667×200, standing in for the keyboard being up)
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The bar stops being sticky at these sizes. When the nickname field is in use in landscape, or after scrolling to the pictures at 200% text, neither Save nor Cancel is on screen. At 200% text the preview also scrolls under the status bar, so the time is dark on dark.
- **Principle:** Keep the submit button visible with the keyboard up [mobile:HIG-KEYBOARD]; THEME.md '200% text': top bar and buttons stay on screen
- **Fix:** Keep this page's bar sticky at every size, with its background covering the status bar area. At a short height, make it a single 44 pt row. At 200% text, hold Cancel and Save at 22 px in the sticky row and let only the title scroll away.

### R5 · 2 Minor · The nickname stops at 20 characters without saying so
- **Element:** Name and picture › Nickname field, 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Typing 'Personal laptop from the office' leaves 'Personal laptop from'. Further keys do nothing and nothing explains why.
- **Principle:** State limits before or as people reach them [NNG-H5] [WCAG-3.3.2]
- **Fix:** Show a count at the right of the 'Nickname' label from 15 characters on ('17 of 20'), and have VoiceOver announce it when the limit is reached.

### R6 · 2 Minor · Emoji pictures are dim and small on the notification
- **Element:** Lock screen › Notifications › picture (40 pt), and the edit page's preview
- **Evidence:** Likely
- **Problem:** Caused by this round. The brown briefcase is about 23 px on a mid-grey tile (#494d54) inside a dark grey notification, so it sinks into the background. The photo beside it stands out clearly. The picture is there to show work or personal at a glance, and the emoji version does that poorly.
- **Principle:** Meaningful graphics need to stand out from what is next to them [WCAG-1.4.11] [NNG-VH]
- **Fix:** Draw emoji pictures on a light tile, such as #e8ebf0 as on the Macs page, in both schemes. Raise the emoji to about 28 px of the 40. The app creates this image, so it can set the tile itself.

### R7 · 2 Minor · Nothing tells people they can name a Mac
- **Element:** Macs and One Mac, 'Two Macs, nothing set' state; One Mac › Edit
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With two un-named Macs, the list shows two identical laptop icons and no hint that they can be changed. The only way in is a button that just says 'Edit' on a page that also holds connection and alert settings, so it doesn't say what it edits.
- **Principle:** Will users notice the action and connect it with the result they want? [NNG-CW] [NNG-H6]
- **Fix:** On One Mac, make the picture and name open the edit page too, and name the button 'Name and picture' for VoiceOver. While a Mac has neither, make the visible button read 'Name this Mac'. After a second Mac is connected, open Name and picture once as the last step, with a Skip button.

### R8 · 2 Minor · 'Another emoji' offers only 12 more
- **Element:** Name and picture › Another emoji sheet
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The row promises any emoji but opens a fixed set of 12, with no search or typing. Someone who wants their company's or team's emoji can't have it.
- **Principle:** The label should match what happens [NNG-H2]; control and freedom [NNG-H3]
- **Fix:** Open the iOS emoji keyboard on a one-character field and take the first emoji typed. If the 12 tiles only stand in for that keyboard, say so in the design's notes.

### R9 · 2 Minor · VoiceOver loses the preview and its place between pages
- **Element:** Name and picture › preview; moving between Macs, One Mac and Name and picture
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The preview is exposed as one image called 'How its notifications look', so a VoiceOver user never hears the project and Mac name it shows. Opening a Mac, opening Edit and saving each dropped focus to the page body. THEME.md says focus goes to the new screen's title.
- **Principle:** Text alternatives carry the same content [WCAG-1.1.1]; focus order [WCAG-2.4.3]
- **Fix:** Label the preview with its content, for example 'Preview: Question, Work, webapp. Which page should it link from?', and update the label as the name changes. Move focus to the title when a page opens, and back to Edit after Save or Cancel.

### R10 · 1 Cosmetic · A chosen emoji disappears when you try another picture
- **Element:** Name and picture › Picture grid, after 'Another emoji'
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I picked the octopus from the sheet and it got its own tile. Tapping House to compare removed that tile, so going back means opening the sheet and finding it again. A chosen photo does keep its tile.
- **Principle:** Let people reverse a choice easily [NNG-H3]; consistency [NNG-H4]
- **Fix:** Keep the last emoji chosen from the sheet as a tile until the page closes, as the photo already does.

### R11 · 1 Cosmetic · Two picture controls say something slightly different from what they do
- **Element:** Name and picture › Picture grid › first tile; 'Discard changes?' sheet
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The first tile looks like a laptop picture, but choosing it removes the picture from the notification; only its VoiceOver name says 'No picture'. The discard sheet has both Close and Keep editing, which do the same thing.
- **Principle:** Match what the control shows to what it does [NNG-H2]; every element earns its place [NNG-H8]
- **Fix:** Show 'None' in words on the first tile. Drop Close from the discard sheet and keep only Keep editing and Discard.

## What works

- Project and Mac share one bold line under what happened, so a normal-length alert answers both questions at a glance.
- The live notification preview at the top of the edit page shows the result of each change before saving.
- The defaults are sensible: one un-named Mac shows only the project, un-named Macs fall back to the computer's name, and One Mac still shows that name under the nickname.
- Cancel asks before discarding a changed name or picture, and Esc returns to the page with the typed name intact.
- The nickname is on a soft card with its label inside, as lesson L10 asks. Text contrast passed on the app's own screens in every size and scheme measured; the only contrast flags were on emoji, which the tool can't judge.

## Not checked

- How iOS really draws these alerts: the picture's size and place, where the line cuts, grouping, alerts collapsed until held, and the Watch and banner versions. The canvas only imitates them.
- Real VoiceOver output, a real iPhone, haptics and motion.
- The iOS photo picker and square crop, photo permission, and the emoji keyboard. The prototype only shows a message for the photo.
- The on-screen keyboard. The canvas has none; I stood in for it with a 667×200 frame in landscape only.
- Where the nickname and picture are stored, whether other phones see them, and what happens when they are saved while that Mac can't be reached. The design doesn't say.
- How nicknames and pictures appear in the rest of the app: the Macs filter, rows on Needs me and Goals, Search, and the project chooser. Those screens aren't in this design.
- Loading, no Macs connected, a failed save, and three or more Macs. No state is provided for them.
- Back on Macs, Connect a Mac, and the lock screen's answers are stubs, so where they lead wasn't judged.
- Landscape was checked only at 667×375 on One Mac and Name and picture. The 320-wide check covered only Name and picture. Dark mode covered Name and picture, and Macs and One Mac with a Mac unreachable.
- One reviewer finds only some of the problems. A second reviewer or a short usability test will find more.
