## Verdict

This is a macOS desktop app with pointer and keyboard. I reviewed it at laptop-125 (1536×864, large width), desktop-qhd (2560×1440) and the 720×480 minimum window, in light and dark, in the default, loading, empty and down states. The evidence is the ultrahand canvas build, used with real mouse and keyboard input through the driver, plus `inspect` measurements and the source in src/7-lines.css and src/8-lines.js. Blurred, the line page reads as organised: a calm three-column ledger where nightly → early access → official runs left to right, and the newest build in each column is a quietly raised card. That grid also answers the owner's note about the empty space on the right. `inspect` found no text-contrast failures in either scheme on line, mine, build or releases. Every small target passes WCAG 2.5.8 by spacing. Count: 1 Major, 8 Minor, 4 Cosmetic. The top problem is the channel filter on Your work. With Early access picked, the table drops each task's furthest channel, the task that isn't in any build shows "Next nightly, tonight at 2:00 AM" under the Early access heading, and tasks that never reached EA stay as rows of dashes. That breaks the owner's explicit requirement: filter by channel and still show each task's furthest channel. Out of scope, seen in passing: the canvas preset for laptop-125 reports its platform as "windows" and draws Windows window buttons, while desktop-qhd draws macOS traffic lights. The existing shell's search palette also leaves the controls behind it in the tab order.

## Findings

### R1 · 3 Major · Channel filter on Your work hides the furthest channel and mislabels the unbuilt task
- **Element:** Line (mobile) › Your work › channel picker set to Early access › task table, 1536×864, light, default
- **Evidence:** Confirmed
- **Problem:** With Early access chosen through the real menu, three things go wrong. T824 (in no build yet) shows "Next nightly, tonight at 2:00 AM" in the Early access column. T812 and T809 show only "1.88 build 3/2" with no sign that they already reached the official 1.87 RC 1. T821 and T806, which never reached EA, stay as rows of dashes. A user filtering to EA is told the wrong thing about how far their work got, and the one view built to answer that question no longer answers it.
- **Principle:** Owner requirement (filter by channel while still showing each task's furthest channel); Visibility of system status [NNG-H1]; Match with the real world [NNG-H2]
- **Fix:** In mineView's cell function, show "Next nightly…" only when the column is 'nightly', not whenever c === chs[0]. Under a channel filter, add a fixed "Furthest" column after the filtered one that shows the task's furthest build with its check glyph (for example "✓ 1.87 RC 1 · Official"). Move tasks with no build in the chosen channel under a collapsed "Not in early access yet (2)" group, so they're out of the way but still easy to find.

### R2 · 2 Minor · Build card's "N yours" disagrees with the build page's "Your tasks"
- **Element:** Line › Early access column › 1.88 build 3 card ("3 yours") vs Build › 1.88 build 3 › Your tasks (4)
- **Evidence:** Confirmed
- **Problem:** The card counts only tasks new in this build (b.yours). The page also counts T809, which was carried over from build 2. The same fact shows two different numbers one click apart, so the user can't trust either.
- **Principle:** One fact, one place [SEC-7]; Consistency [NNG-H4]
- **Fix:** Use one count: either yours + carried on the card ("4 yours"), or split both places the same way ("3 new yours · 1 carried"). Also show "carried from build 2" next to T809 on the build page.

### R3 · 2 Minor · Right-click on a one-channel build row opens a generic menu named with an internal id
- **Element:** Line (desktop, one channel) and channel-filtered list › build row title (.tt, data-act=build, no data-ref)
- **Evidence:** Confirmed
- **Problem:** Right-clicking a row in the one-channel list opens "Actions for ea-1.88-3" with only Open. The card in the three-column view offers Open, Copy the tag, Copy the name and Open the CI run. Pressing Escape on the generic menu drops focus to body. The same object gets a different menu depending on where it's shown, and the menu's name exposes an internal id.
- **Principle:** Consistency [NNG-H4]; Match with the real world [NNG-H2]; Focus order [WCAG-2.4.3]; desktop:HIG-CONTEXT
- **Fix:** Give the row's .tt button data-ref="<build id>" so it reaches the build context menu. Name every build menu with its display name ("1.88 build 3"). On Escape, return focus to the row that opened the menu.

### R4 · 2 Minor · Shift+F10 opens no context menu on a focused build card
- **Element:** Line › any build card (.bc) focused by Tab, 1536×864
- **Evidence:** Confirmed
- **Problem:** DESIGN.md says ⇧F10 opens the context menu, but on a focused build card nothing happens. Copy the tag and Open the CI run therefore have no keyboard route from the card; keyboard users have to open the build page and find them there.
- **Principle:** Keyboard [WCAG-2.1.1]; Context menu from keyboard [MS-KBD] [desktop:HIG-CONTEXT]
- **Fix:** Handle Shift+F10 and the ContextMenu key on .bc and on list rows. Open the same build menu anchored to the element's bottom-left, with focus on its first item.

### R5 · 2 Minor · At the minimum window the channels stack and Official ends up about three screens down
- **Element:** Line (mobile) › channel grid, 720×480 min window (pane under 760px)
- **Evidence:** Confirmed
- **Problem:** Below 760px the container query turns the grid into one column, ordered Nightly, then Early access, then Official, with five nightlies first. The channel people check most (what's official) is the furthest away, and the stages can't be compared side by side.
- **Principle:** Narrowing keeps the order [SCR-6]; Frequent in view, rare behind [SEC-8]
- **Fix:** Below 760px, keep three columns but show only the newest build per channel (one card each, with "Show 4 more" under each). Or stack in reverse order (Official, EA, Nightly) and cap each channel at 2 builds with a "Show N more" link.

### R6 · 2 Minor · The green check means two different things
- **Element:** Your work table (check marks only the furthest channel) vs Task panel › Builds (every reached channel is checked)
- **Evidence:** Confirmed
- **Problem:** In the table, a ✓ marks only the furthest stage a task reached. In the task panel, every channel the task is in gets one. Someone moving between the two can read "no check" in the table as "not in that build".
- **Principle:** Consistency and standards [NNG-H4]; Use of colour/glyph [WCAG-1.4.1]
- **Fix:** Use ✓ for "in this build" in both places, and mark the furthest stage with a separate cue: bold name plus a "Furthest" label in the panel, matching the table's bold .far cell.

### R7 · 2 Minor · Three-dash progress track has no legend, and its empty segments are nearly invisible
- **Element:** Your work › list layout (<760px) and panel › .trk track
- **Evidence:** Confirmed
- **Problem:** Off segments use --outline (#dcd7cd on the light surface, #34312d on dark), about 1.3–1.4:1 against the background. They barely show, and nothing says the three dashes mean nightly, EA, official. The "Furthest:" text carries the meaning, so the track is decoration that doesn't explain itself.
- **Principle:** Non-text contrast [WCAG-1.4.11]; Recognition rather than recall [NNG-H6]
- **Fix:** Give off segments a 3:1 colour (light #a39d92, dark #6e6962 against their surfaces) and add aria-label/title "Nightly ✓ · Early access ✓ · Official –". Or drop the track and keep the text.

### R8 · 2 Minor · Failed nightly says it had 4 changes but doesn't list them
- **Element:** Build-failed › nightly 2026-12-03 (run 1234) page
- **Evidence:** Confirmed
- **Problem:** The page says "Its 4 changes went into run 1234" but shows neither the changes nor the user's own tasks among them. Users can't tell whether their work was in the failed build, which DESIGN.md says a failed release must show ("was in it").
- **Principle:** Visibility of system status [NNG-H1]; Help users recover from errors [NNG-H9]
- **Fix:** List the 4 changes under a "Was in it" heading, with the user's own tasks first and marked "yours", and link "run 1234" so they can see where those changes went next.

### R9 · 2 Minor · Releases overview: unbuilt tasks for mobile sit under the desktop line
- **Element:** Releases overview › "mobile · in no build yet" group
- **Evidence:** Confirmed
- **Problem:** The group of merged mobile tasks not yet in any build sits after the desktop line's row, not under mobile's. The Official cell also shows 1.87 RC 1 (a prerelease), not the live 1.86, so the overview doesn't say what's actually shipped.
- **Principle:** Group label above its members (LESSONS L1); Proximity [SEC-2]; Visibility of system status [NNG-H1]
- **Fix:** Nest the unbuilt group inside the mobile row (or directly under it). In the Official cell, show the live release first ("1.86"), with "1.87 RC 1 · Prerelease" as a second line.

### R10 · 1 Cosmetic · "Bits on" vs "Feature flags" for the same thing
- **Element:** Build page › aside › "Bits on" vs task panel › "Feature flags" (DESIGN.md)
- **Evidence:** Confirmed
- **Problem:** The same concept has two names in the app. The owner says "bits", so "Feature flags" is the odd one out.
- **Principle:** Consistency [NNG-H4]; Speak the user's words [NNG-H2]
- **Fix:** Use one term everywhere. "Bits" matches the owner's word, so rename the panel's section to "Bits" (or both to "Bits on").

### R11 · 1 Cosmetic · Build tag wraps in the middle of the token
- **Element:** Build › aside (280px) › Tag value, 1536×864
- **Evidence:** Confirmed
- **Problem:** overflow-wrap:anywhere splits "mobile_earlyaccess_1.88-build.3" across lines at an arbitrary character, so it's hard to read and to select.
- **Principle:** Aesthetic and minimalist design [NNG-H8]
- **Fix:** Allow breaks only after _ and - (insert <wbr> there) and keep overflow-wrap:anywhere as a last resort; or show the tag in monospace with a Copy button and an ellipsis.

### R12 · 1 Cosmetic · Content capped at 1440px leaves the bottom of a large window empty
- **Element:** Line › channel grid at 2560×1440
- **Evidence:** Confirmed
- **Problem:** With .col.lines max-width 1440 and five builds per column, about 60% of the window below the grid is empty, the kind of unused space the owner asked to fill.
- **Principle:** Large displays show more [HIG-MACOS]
- **Fix:** Size the number of builds per column to the height (for example, fill the space up to 12 before "Show N more"), and let the Your work table sit under the grid when the height is 1200 or more.

### R13 · 1 Cosmetic · "your T812 changed it" sits off the meta row's baseline
- **Element:** Your work › Others' changes in your files › row meta line
- **Evidence:** Confirmed
- **Problem:** The smaller trailing note sits lower than the name and file path beside it, so the line looks ragged.
- **Principle:** Alignment [SCR-4]
- **Fix:** Use align-items: baseline on the meta row, or give the note the same font-size and line-height as the path.

## What works

- The pipeline reads left to right (Nightly beta → Early access → Official) in a three-column grid that uses the width the owner wanted filled. The newest build per channel is marked quietly with a raised card, not with an accent.
- The channel filter is a pop-up menu, not tabs (LESSONS L2). It works with the keyboard, and focus returns to the picker.
- Names are clear: "1.87 RC 1" with a Prerelease tag, "nightly 2026-12-03 (run 1234)". Failed status uses a glyph and words, not colour alone. No contrast failures in light or dark.
- Opening a build moves focus to its h1. Escape closes the task panel and returns focus to the row. The task panel's Builds section shows every channel at once. Find works both ways (task → build, build → tasks) with ArrowDown/Enter. The loading skeleton keeps the layout. The down state shows a banner with Restart the board. Empty states give the tb command and the tag patterns.

## Not checked

- 200% text size on the new screens, and the minimum 720×480 window on the mine and build screens (the line screen was checked at the minimum).
- The composition audit script (shared/composition/audit.mjs) wasn't run. Composition was judged from screenshots and the source.
- Screen reader output (VoiceOver), and whether status changes are announced (WCAG 4.1.3).
- The real macOS menu bar and native window chrome. The canvas preset for laptop-125 reports platform "windows" and draws Windows buttons (out of scope, seen in passing).
- Native select popups. Option picking went through the driver's choose step or the app's own menus.
- Lookup by T-number (the prototype only resolves MOB- refs). "Show N earlier", the webapp line and the CI links are toast or link stubs.
- Whether the build page's Empty state should differ from its default; pgBuild ignores the empty state, so it renders the full page.
- The desktop line screen (line-desktop) was only checked for its context menu, not walked in full.
- Out of scope, seen in passing: the existing search palette leaves the controls behind it in the tab order (focus not kept inside the modal).
- Real devices, motion and reduced-motion. One reviewer misses problems that others catch, so a second reviewer or a usability test is worth doing.
