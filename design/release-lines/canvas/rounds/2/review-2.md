## Verdict

This is a macOS desktop app used with a pointer and keyboard, reviewed as the brief asked: a check of the fixes for R18–R30. I used the canvas build (index.html) and fix-1.diff, drove the canvas with real mouse, wheel and keyboard input through drive.mjs, and measured with inspect. Sizes covered: laptop-125 (1536×864), desktop-qhd (2560×1440), snap-half (960×1080), mac-half (720×900), browser (1280×720) and the 720×480 minimum window, in light and dark, at 100% and 200% text, in the default and down states. Blurred, the Releases overview now reads as organised. 'studio' and 'webapp' are clear title-weight group headings with a strong rule under them, build names are bold, and the blank cells now say 'Not used' or 'None', so R19 is fixed. The build page still reads cleanly: header, then a tab bar, then groups, with the facts on the right. Most fixes hold:
- Tab counts read 'N of total' while filtering ('39 of 412').
- A goal-name match brings its whole group.
- The fold arrow turns (matrix 0,-1,1,0 when folded).
- The dark placeholder no longer fails contrast.
- The header names its baseline ('202 changes since 1.88 build 2', '14 changes since 1.86 · same code as 1.87 build 4').
- Older moves focus to the new h1.
- Switching tabs puts the bar at the top of the pane (checked at 100% canvas zoom).
- The bar stops sticking at 720×480.
The new problems are at the edges of these fixes. The filter neither shows nor announces a search status. In the down state it still reports whole-scope results the board can't have sent. The down tail's Try again is rendered as disabled. The new day groups show only the first day, and the 'Before 1.88 build 2' group (1,662 of 1,826 rows) appears only after paging through 164 rows. With the facts now first in reading order, narrow windows open on facts with no list in view. Counts: 0 Major, 6 Minor, 2 Cosmetic. The top problem is R31: filter results are neither announced nor shown as in progress, now that the filter really goes to a service.

## Findings

### R31 · 2 Minor · The filter shows no searching state and doesn't announce its result count
- **Element:** Build › 1.88 build 3 › tab bar › Filter field [data-bq] and tab counts, Everything scope, 1536×864, light and dark, default state
- **Evidence:** Confirmed
- **Problem:** The filter now asks the background service, but nothing shows that a search is running. The result ('39 of 412' in the tab names, or 'Nothing here matches …') replaces the list silently. The only live region on the screen is the toast stack, so screen-reader users get no word that the list changed or how many rows matched. On a real round trip, sighted users will see the old list or an empty group of skeletons with no 'searching' cue.
- **Principle:** Status messages [WCAG-4.1.3]; Visibility of system status [NNG-H1]
- **Fix:** Add a line under the bar, <p class="var" role="status" aria-live="polite">, that reads 'Searching 412 tasks…' while the service works, then '39 of 412 tasks match "push"' (or the no-match text). Only show 'Nothing here matches' after the service has answered. Keep the 'N of total' tab counts as they are.

### R32 · 2 Minor · With the board down, the filter still reports whole-scope results
- **Element:** Build › 1.88 build 3 › Your tasks › Filter 'sync', Everything scope, state = down, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** The banner says 'Can't reach the board. Showing what it sent at 11:42 AM', yet typing a new query gives 'Your tasks 61 of 412' and 'Other people's changes 1 of 1,826'. Those counts would need the service that is offline. People will trust a 'no match' or a count that was never computed.
- **Principle:** Visibility of system status: no claimed success in the error state [NNG-H1]; Help users recognize and recover from errors [NNG-H9]
- **Fix:** When the state is down, filter only the cached rows and say so in the status line: 'Board offline · searched the 14 loaded tasks, not all 412'. Show the tab count as '14 loaded' rather than 'N of 412', and hide the 'Nothing matches' text in favour of 'Can't search everything until the board is back · Restart the board'.

### R33 · 2 Minor · The down-state 'Try again' is shown and announced as disabled
- **Element:** Build › 1.88 build 3 › Other people's changes and Your tasks › list tail ('134 changes load when the board is back. Try again'), state = down, 1536×864, light and dark
- **Evidence:** Confirmed
- **Problem:** The new Try again button picks up the down state's class 'off'. It gets aria-disabled="true" and opacity 0.45, the same grey as the disabled Newer button. The only recovery action next to the message looks and reads as unavailable. Clicking it anyway shows a toast that the board is offline.
- **Principle:** Looks like what it is: disabled only when it is [WCAG-4.1.2]; Help users recover from errors [NNG-H9]
- **Fix:** Exempt this button from the 'off' treatment: drop aria-disabled, set opacity 1 and colour var(--on-surface). On press, show 'Reconnecting…' in place of the button, then the result. Or, if retrying here can't work, remove it and point to the banner: '134 changes load when the board is back · Restart the board' (the same action as the banner's button).

### R34 · 2 Minor · The day groups show only the first day, and 'Before 1.88 build 2' appears only after paging through 164 rows
- **Element:** Build › 1.88 build 3 › Other people's changes, Everything in it (1,826), 1536×864, light, default
- **Evidence:** Confirmed
- **Problem:** Only one heading, 'Dec 2 · 38', renders, with 30 rows and then 'Loading 1,796 changes' inside that day's group. The Dec 1, Nov 30, Nov 29 and Nov 28 headings, and the 'Before 1.88 build 2 · 1,662' group that holds 91% of the list, stay hidden until earlier pages load. The day headings don't fold or stick, so the structure meant to make 1,826 rows usable can't be seen or used to jump. A tail count of 1,796 under a group of 38 reads as wrong.
- **Principle:** Recognition rather than recall [NNG-H6]; Flexibility and efficiency [NNG-H7]; Grouped by space [SEC-2]; owner's note 'This list is going to be humungeous'
- **Fix:** Render every day heading and the 'Before …' heading up front with the counts the service already sends. Page rows into each group as it scrolls into view, with a per-group tail ('Loading 8 more from Dec 2'). Make the headings fold buttons like the goal groups (aria-expanded), with 'Before 1.88 build 2' folded by default in Everything. Make each heading position: sticky; top: <bar height> so the current day stays in view.

### R35 · 2 Minor · At narrow windows the build facts now come before the lists and push them off the first screen
- **Element:** Build › 1.88 build 3 › aside 'Build facts' stacked above the tabs (container < 860px), 720×480 and 720×900 (mac-half), light, 100% text
- **Evidence:** Confirmed
- **Problem:** Moving the aside first in the DOM also moves it first visually once the columns stack. At the 720×480 minimum, the first screen shows only the header, Bits on and the Tag, Branch, Commit and CI run facts; the tab bar is at the bottom edge and no task or change row is visible. At 720×900 the tabs start 345px down and the first row 435px down. The secondary facts now outrank the primary lists at every width below 860.
- **Principle:** The work dominates [SCR-1]; Narrowing keeps the order [SCR-6]
- **Fix:** Keep the aside first in the DOM for wide layouts, but in @container lp (width < 860px) collapse it to one line under the header: 'release/1.88 · 8f3c21a · CI #5521 · Bits on: 2', a disclosure button ('Build details') with aria-expanded that opens the full list. The tabs then start about 60px below the header.

### R36 · 2 Minor · Older and Newer dead-end at the version boundary with false tooltips
- **Element:** Build › header › Older / Newer, 1.87 build 4 and 1.88 build 1, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** On 1.87 build 4, Newer is disabled with the title 'This is the newest', although 1.88 build 1–3 are newer on the same Early access channel. On 1.88 build 1, Older is disabled with the title 'No older build', although 1.87 build 4 and 3 exist, and its header reads '11 changes' with no baseline, unlike every other build. People stepping through builds hit a wall and are told something untrue.
- **Principle:** Visibility of system status [NNG-H1]; User control and freedom: no dead ends [NNG-H3]
- **Fix:** Keep stepping within the version, but at the ends change the disabled button's title (and add aria-describedby) to say why: 'Newest 1.87 build. Newer on Early access: 1.88 build 3'. Give it a link next to the buttons: 'Next version: 1.88 build 1 ›' or '‹ Previous version: 1.87 build 4'. Give the first build a baseline: '11 changes since 1.87 build 4' (the previous build on the channel).

### R37 · 1 Cosmetic · At 200% text on windows 560px or taller, the sticky bar is still three rows tall
- **Element:** Build › 1.88 build 3 › .bl-bar, Other people's changes, 1280×720 (browser preset), 200% text, light
- **Evidence:** Confirmed
- **Problem:** The 560px height switch ignores text scale. At 1280×720 and 200% text the bar stays sticky at 156px of a 672px pane (23%). It wraps into three rows (tabs; scope and chip; Filter alone), so about five list rows show at a time.
- **Principle:** Short height × 200% text (pass 7) [WCAG-1.4.4]
- **Fix:** Base the switch on the bar's share, not a fixed height: set data-short when bar.offsetHeight > 0.15 × main.clientHeight. Or keep the Filter on the scope row with flex: 1 1 200px, so the bar is two rows (about 104px at 200%).

### R38 · 1 Cosmetic · Build names aren't bold in the narrow Releases layout
- **Element:** Releases › stacked overview (.ov-l), 720×480 and 720×900, light, 100% and 200% text
- **Evidence:** Confirmed
- **Problem:** The R19 emphasis only covers the table (.ov td > .cellb). In the stacked layout, 'nightly run 1234', '1.88 build 3', '1.87 RC 1', '2.75' and 'v2.8.0' are weight 400, while the line names above them are bold. The narrow view loses the hierarchy the wide one gained.
- **Principle:** One look per role [SEC-4]; Consistency [NNG-H4]
- **Fix:** Extend the rule: .ov-l .cellb, .ov-l .cellb span { font-weight: 600; }. Leave 'Live: 1.86' at 400 as in the table.

## What works

- Releases overview (R19): the project names are clear title-weight headings with a strong rule under them, build names are bold, and the empty cells read 'Not used' and 'None' at label size. It holds in dark and at 2560×1440. inspect found no contrast failures in either scheme.
- Filter (R18 and R26): a goal-name match brings its whole group ('push' gives Push notifications · 39), and the tab counts read '39 of 412' and '1 of 1,826'. The accessible name says what is searched while the placeholder is just 'Filter'. The dark-mode placeholder now passes; inspect lists no contrast issue on the build page in dark.
- Header baseline and navigation (R22 and R23): every build except the first of a version names its baseline ('202 changes since 1.88 build 2', '14 changes since 1.86 · same code as 1.87 build 4'). Older steps 1.88 build 3 → build 2 → build 1, and focus lands on the new h1 each time.
- Fold and rows (R21, R29 and R30): the fold chevron points right when folded and down when open, the count sits inside the fold button ('Offline sync 14'), and 'Furthest' only appears when it differs from this build. Switching tabs at 100% canvas zoom leaves the bar at the top of the pane with the list just below it (anchor 0px, panel 90px). At 720×480 the bar is static.

## Not checked

- Tab-switch scroll at the canvas's Fit zoom (87%): the tabs then land about 76px too far, hiding the 'Dec 2' heading and first row under the sticky bar. The cause is the prototype mixing transformed getBoundingClientRect px with scrollTop CSS px, not the design; at 100% canvas zoom it is right. Measure in CSS px (divide by the frame scale) if reviewers will use Fit.
- Real service search, paging and reconnect: the filter answers instantly and rows never page in (Push notifications · 39 shows only skeletons), so search latency and paging can't be tested.
- VoiceOver output: the tab-name changes, the fold state, the aria-busy tails and the 'Build facts' complementary landmark navigation.
- The macbook, laptop-hd and desktop-fhd presets weren't inspected one by one; I covered 1536×864, 2560×1440, 960×1080, 720×900, 1280×720 and 720×480.
- The Line, Your work, Find and failed-nightly screens weren't walked again, because the fixes don't touch them. The loading and empty states weren't rechecked.
- The composition audit script and the native macOS menu bar and window chrome. Motion of the fold-arrow transition, and reduced motion.
- Whether 1.87 build 3, reached by Older from 1.87 build 4, is listed anywhere on the line page (it shows 4 of 16 Early access builds); I didn't look for a 'show more'.
- Seen in passing, out of scope: in the down state every plain button in the pane, including Older, has the same 45% grey as the disabled Newer button. In the Releases tab order, the 'Live: 1.86' button's accessible name is just '1.86'. R10 and R12 stay open by choice, and R23's date order on the line page is kept by choice.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
