## Verdict

The request is met. Each Mac's row now ends in three dots, and they open a bottom sheet that takes the Macs sheet's place, with Back. I reviewed the iOS canvas build with real clicks, taps and keys at 375, 393 and 430 wide, plus landscape (852 × 393) and 320 wide. That covered spot checks of dark mode, 200% text and the Mac sheet's data states.

First impression: the sheet reads as organised. The Mac comes first, then its connection, then two actions, and nothing about it looks cluttered.

There are no 4s or 3s. I found 3 Minor and 5 Cosmetic findings: 5 caused by this round, and 3 still open from last round (they keep their old IDs, R2, R6 and R9). New findings start at R11.

The top problem is R11: a long Mac name at 200% text fills about 60% of the new sheet with a title that doesn't scroll away and breaks words in the middle.

## Findings

### R2 · 2 Minor · With several Macs, Hours, usage and alerts repeats every Mac three times
- **Element:** Hours, usage and alerts › whole page, Five Macs state
- **Evidence:** Confirmed
- **Problem:** Already there, still open from last round. The code still lists every Mac under Work hours, again under Claude usage and again under Alerts. With five Macs the page is long and Alerts comes last. I confirmed this from the code and did not measure the page length again.
- **Principle:** Few groups, frequent things in view [SEC-3] [SEC-8]; visibility of system status [NNG-H1]
- **Fix:** From three Macs up, add a fixed three-part control under the title (Hours, Usage, Alerts) that jumps to each section. Put the finishing count on the same line as the status when it fits.

### R6 · 2 Minor · The edit page loses its title at 200% text
- **Element:** Name and picture › top bar › title, 375 × 667, 200% text
- **Evidence:** Confirmed
- **Problem:** Already there, still open from last round. The bar shows only Cancel and Save, and the words Name and picture are gone. The page is now reached from the new sheet, so nothing on it says what it is for at large text.
- **Principle:** Text resizes to 200% without losing content [WCAG-1.4.4]; Dynamic Type [mobile:HIG-TYPE]
- **Fix:** When Cancel, the title and Save don't fit on one line, put the title on its own line below the bar, left-aligned at 16 px and allowed to wrap.

### R11 · 2 Minor · A long Mac name takes over the sheet at 200% text
- **Element:** Mac sheet › header, Five Macs state, the Mac named Morgan's 16-inch MacBook Pro (Engineering), 375 × 667 and 852 × 393 at 200% text
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The title sits in a narrow column between Back and Close, so at 375 wide it runs to seven lines and breaks words: Morgan' / s, MacBoo / k, Engine / ering. The header stays fixed, so about 400 of the sheet's 635 px never scroll. In landscape it holds 185 of 322 px and cuts through Name this Mac at the end of the scroll. Any Mac without a nickname shows its own name, so long names are likely. The Disconnect question has a similar problem, with a six-line title and its buttons below the fold.
- **Principle:** Text resizes without loss, and fixed bars leave room for content [WCAG-1.4.4] [WCAG-1.4.10]; THEME.md, 200% text: top bar words are held to 22 px
- **Fix:** Hold the sheet's title and Close to 22 px at large text, as the theme already says for the top bar. When the name still needs more than two lines, keep only Back and Close in the fixed row and put the full name below it, across the full width, scrolling with the content. Replace overflow-wrap: anywhere with break-word plus hyphens: auto.

### R9 · 1 Cosmetic · The Search button covers content until you scroll
- **Element:** Hours, usage and alerts › bottom right, 375 × 667, Two Macs state
- **Evidence:** Confirmed
- **Problem:** Already there, still open from last round. On arrival, Search lies over Personal's weekly figure, so 34% used and its reset time can't be read until you scroll.
- **Principle:** Controls and content stay clear of overlays [NNG-FITTS] [NNG-H8]
- **Fix:** Shorten the page as in R2. Move the Notifications off notice above Work hours, and keep the space at the end of the page so the last row clears the button.

### R12 · 1 Cosmetic · Disconnect uses the same red icon as Can't reach it
- **Element:** Mac sheet › Disconnect row and the badge on the Mac's picture, One Mac unreachable state, light and dark
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The crossed-out Wi-Fi sign means the Mac isn't answering on the picture's badge, and means remove this Mac on the last row. Both are red and both are on screen together. On a Mac that is connected, the red sign can also look like a fault at a glance. The word beside it keeps the meaning recoverable.
- **Principle:** One sign, one meaning [NNG-H4]
- **Fix:** Keep the crossed-out Wi-Fi sign for Can't reach it only. Give Disconnect a different icon, such as a broken link or a minus in a circle, in the same red.

### R13 · 1 Cosmetic · The sheet says Looking for it twice
- **Element:** Mac sheet › line beside the picture and Same network row, One Mac still connecting state, 393 × 852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Looking for it appears beside the picture and again under Same network, two lines apart. The second one adds nothing.
- **Principle:** One fact, one place [SEC-7]; LESSONS.md L9, drop what the reader can infer
- **Fix:** While the phone is looking, show only Mac Studio beside the picture and leave Looking for it in the Same network row. When there is no nickname, centre the picture's row on the status instead, so it isn't empty.

### R14 · 1 Cosmetic · Cancelling Disconnect or an edit loses your place in the sheet
- **Element:** Mac sheet › focus after Back or Cancel on Disconnect, and after Cancel or Save on Name and picture
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Focus goes to the sheet's title instead of the row that was used. A VoiceOver or keyboard user has to move past Back, Close and the connection rows again. Back from the Mac sheet to the Macs sheet already does this right and returns to the same three dots.
- **Principle:** Focus returns to what opened the view [WCAG-2.4.3] [desktop:APG-DIALOG]
- **Fix:** When the Mac sheet reopens from Disconnect, focus the Disconnect row. When it reopens from Name and picture, focus that row. Keep the title as the focus only when the sheet is first opened.

### R15 · 1 Cosmetic · With one Mac, the row doesn't tell VoiceOver what it opens
- **Element:** Macs sheet › the single Mac's row, One Mac state
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The three dots are only a drawing inside the row's button. Its name is MacBook Pro 4 agents working, and it isn't marked as opening a dialog. With several Macs, the dots are named More about Work and are marked. The same sign is described two ways.
- **Principle:** Consistent names and exposed behaviour [NNG-H4] [WCAG-4.1.2]
- **Fix:** Add aria-haspopup="dialog" to the single row and a hint, More about this Mac, after its visible text. In the iOS app, use an accessibility hint.

## What works

- The three dots are 48 × 48, sit apart from the filter tap, and are named for their Mac. At the default size they read clearly beside the tick when a Mac is selected.
- Back from the Mac sheet returns to the same Mac's three dots, and Close or Esc returns to the button on Goals. The filter stays as it was.
- Saving or cancelling an edit brings the Mac's sheet back with the new name already shown there and on the Goals rows. An unsaved name asks before it is discarded.
- Disconnect now has both Cancel and Back beside it, and says what will happen, including when the Mac can't be told. In the unreachable state, measured contrast and target sizes passed on the Mac sheet and the Disconnect question, in light and dark.

## Not checked

- VoiceOver speech, real Dynamic Type, haptics and a real iPhone. The canvas can't show them.
- Swipe down to dismiss a sheet, the edge swipe back from Name and picture, and the motion when one sheet replaces another.
- What Try again, Set up and Connect a Mac lead to. They are stand-ins here, so I could not judge the result of trying again or its failure.
- The iOS photo picker, the emoji keyboard and the layout with the on-screen keyboard up.
- Not every combination of state, size and scheme. Dark mode was measured only on the unreachable Mac at 430 wide, and the Notifications off state was not opened this round.
- The composition audit's section measurements. It ran with the sheet closed, so I judged the sheet's composition from screenshots.
- Focus wrapping inside the sheet. Tab leaves it for the review tool's own controls, which an iPhone doesn't have.
- Outside the scope: pressing Tab in the review canvas's own screen picker raised a script error (keys.map is not a function, index.html line 4300) and showed the Canvas problem banner. That is in the canvas, not the phone design.
- One reviewer finds only some of the problems. A second reviewer or a short usability test will find more [NNG-HE].
