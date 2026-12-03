## Verdict

This is a macOS desktop app used with a pointer and keyboard. I reviewed it at laptop-125 (1536×864), desktop-qhd (2560×1440) and the 720×480 minimum window, in light and dark, at 100% and 200% text, and in the default, loading, empty and down states. I had the canvas build and change.diff, used the canvas with real mouse, wheel and keyboard input through drive.mjs, and measured with `inspect`. Blurred, the build pages read as organised: the header, tabs and a sticky bar, then goal groups, with the side column of facts. The Releases overview doesn't read as organised, and that's why the owner doesn't like it. The project names (studio, webapp) are supposed to anchor the table, but they render as small grey 12px text, quieter than the column headers, because the CSS targets `.pj` and the markup uses `.ov-pj`. Every cell is the same 12px. Your tasks and Other people's changes now plan for huge lists with paging skeletons, and the CI run link's spacing is fixed. But the filter only searches rows that have already loaded. On 1.88 build 3, Everything scope, "push" says nothing matches, although 39 Push notifications tasks exist, and the tab counts stay at 412 and 1,826. In a list the owner calls "humungeous", that gives wrong answers. The promotion wording on the line page and build page ("Promoted to 1.87 RC 1", "From 1.87 build 4", "Was 1.86 RC 2 · from 1.86 build 6") answers the owner's question clearly. Counts: 2 Major, 9 Minor, 2 Cosmetic. The top problem is R18: the filter searches only loaded rows. R10 and R12 stay open by choice and are not rated again.

## Findings

### R18 · 3 Major · The filter searches only loaded rows, so it reports false 'no match' results in huge lists
- **Element:** Build › 1.88 build 3 › Your tasks and Other people's changes › filter field [data-bq], Everything scope, 1536×864, light, default
- **Evidence:** Confirmed
- **Problem:** Typing 'push' shows "Nothing here matches 'push'" although 39 Push notifications tasks are in the scope but not loaded yet. 'sync' shows 7 Offline sync rows out of 61 as if that were all of them. The tab counts stay at 412 and 1,826 while the filter is on, so people can't tell the result is partial. They will believe a task isn't in the build when it is.
- **Principle:** Visibility of system status [NNG-H1]; Help users recognize errors [NNG-H9]; owner's note 'This list is going to be humungeous'
- **Fix:** Send the query to the service and filter the whole scope. While it runs, show 'Searching 412 tasks…' (aria-live=polite). Change the tab count to '7 of 412', and only show the 'Nothing matches' line after the service has answered. Until server search exists, say 'Searching the 120 loaded of 412' and add a 'Load all and search' button.

### R19 · 3 Major · The Releases overview table has no hierarchy: project headers are weaker than the column headers
- **Element:** Releases › overview table (.ov) › project header rows (studio, webapp), cells and build names, 1536×864 and 2560×1440, light and dark
- **Evidence:** Confirmed
- **Problem:** The CSS styles `.ov tr.pj th`, but the rows carry class `ov-pj`, so the project names render as 12px, weight 400, grey. That's quieter than the column headers they should group. Every cell is the same 12px size, and the build names are plain text with no button look. Desktop's unused Nightly and EA cells are blank while other missing values show '–'. At QHD the table is a small block in a large empty field. Blurred, the table reads as a flat grid of grey text, which is what the owner disliked ('I do NOT like how this looks').
- **Principle:** Squint test [SCR-2]; Type scale [SCR-3]; One look per role [SEC-4]; LESSONS L1 (group label above and stronger than its members)
- **Fix:** Rename the selector to `.ov tr.ov-pj th` (or the class to `pj`) and set it to var(--fs-title), weight 650, var(--on-surface), with var(--s4) space above each project. In each cell, show the build name at var(--fs-body), weight 600, in the accent link colour, with date and change count beneath at var(--fs-label), var(--on-surface-variant). Use one marker for an unused channel ('Not used', in label style) instead of mixing blanks and '–'. Cap the table at about max-width 1100px, or let the columns grow at expanded widths so it doesn't float at QHD.

### R20 · 2 Minor · Switching tabs keeps the scroll position, so the new list opens mid-list with its header hidden
- **Element:** Build › 1.88 build 3 › tabs (Your tasks / Other people's changes), 1536×864, light, after scrolling about 776px
- **Evidence:** Confirmed
- **Problem:** After scrolling Your tasks, a click on Other people's changes keeps main's scrollTop. The new list starts partway down, with its first rows and the build header out of view, so people miss the start of the list.
- **Principle:** Visibility of system status [NNG-H1]; Consistency and standards [NNG-H4]
- **Fix:** On tab change, if the bar is stuck, scroll main so .bl-bar sits at its sticky top (scrollTop = bar.offsetTop − header height). Keep a separate saved scrollTop per tab if returning to the same place is wanted.

### R21 · 2 Minor · Folded goal groups show an up-pointing chevron
- **Element:** Build › Your tasks › goal group header (.bg .fold), folded state, all sizes and schemes
- **Evidence:** Confirmed
- **Problem:** The folded group uses a right chevron that also inherits rotate(-90deg) (computed matrix(0,-1,1,0)), so it points up. Up usually means 'expanded, click to collapse', which is the opposite of the real state.
- **Principle:** Consistency and standards [NNG-H4]; Looks like what it is (checklist pass 3)
- **Fix:** Use the down chevron for both states and rotate it −90deg only when aria-expanded=false, or keep the right chevron and set transform: none on .bg .fold[aria-expanded=false] svg.

### R22 · 2 Minor · Change counts don't name their baseline, so promoted builds of the same commit disagree
- **Element:** Build header and line cards › '202 changes', '38 of yours'; 1.87 build 4 (4 changes, 1 of yours) vs 1.87 RC 1 (14 changes, 2 of yours), 1536×864, light
- **Evidence:** Confirmed
- **Problem:** '202 changes' means new since 1.88 build 2, while Everything holds 2,238, and the header doesn't say so. 1.87 build 4 and 1.87 RC 1 are the same commit b6f1d93 but show different counts and 'of yours', because each counts from a different previous build, and neither says which. 1.87 build 4 has no 'New since' label at all. People looking at a promotion will think content changed.
- **Principle:** One fact, one place [SEC-7]; Match with the real world [NNG-H2]
- **Fix:** Write the baseline everywhere the count shows: '202 new since 1.88 build 2' on cards and in the header, and add the missing 'New since 1.87 build 3' label on 1.87 build 4. On a promoted build, add 'Same code as 1.87 build 4' next to the count, and count RC 1 from the previous RC ('14 new since 1.86 RC 2').

### R23 · 2 Minor · Early access mixes release lines, so 'Older' jumps to a different line
- **Element:** Line › Early access channel order (ea-1.88-3, ea-1.87-4, ea-1.88-2, ea-1.88-1) and Build › 1.88 build 3 › Older, 1536×864 and 720×480
- **Evidence:** Confirmed
- **Problem:** 1.87 build 4 sits between 1.88 build 3 and 1.88 build 2. Older on 1.88 build 3 opens 1.87 build 4, while the page says 'New since 1.88 build 2'. After Older, focus fell to body.
- **Principle:** Consistency [NNG-H4]; Focus order [WCAG-2.4.3]; Narrowing keeps the order [SCR-6]
- **Fix:** Order a channel by release line, then build (1.88 build 3, 1.88 build 2, 1.88 build 1, then 1.87 build 4 under a '1.87' sub-label). Make Older/Newer follow the same line as the 'New since' baseline. After Older, move focus to the new page's h1.

### R24 · 2 Minor · The down state still shows 'Loading 134 more' skeletons
- **Element:** Build › Other people's changes › list tail, state=down, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** When the board service is down, the tail still renders grey skeleton rows with aria-busy=true and 'Loading 134 more'. That promises loading that can't happen, and screen readers are told the region is busy forever.
- **Principle:** Visibility of system status: no false progress in error states [NNG-H1]; Help users recover from errors [NNG-H9]
- **Fix:** In tail(), when state is down, render a plain row: '134 more changes will load when the board is back · Try again' (a button), with aria-busy removed.

### R25 · 2 Minor · At 720×480 with 200% text the sticky bar takes over a third of the pane
- **Element:** Build › 1.88 build 3 › .bl-bar (tabs, scope, filter, touch chip), Other people's changes, 720×480, 200% text, light
- **Evidence:** Confirmed
- **Problem:** The sticky bar is 156px of a 432px main area (36%), so only about 1.5 list rows show at a time. The filter placeholder is cut to 'Filter by title, author'. Scrolling a list of 1,826 rows through that slot is very slow.
- **Principle:** Short heights (pass 7); Resize text [WCAG-1.4.4]; Focus not obscured [WCAG-2.4.11]
- **Fix:** Make .bl-bar position: static under @container (height < 600px) and when text scale is above 150%, or put the filter on the same row as the tabs and collapse the chip into the scope menu, so the bar is one row (about 56px at 200%). Shorten the placeholder to 'Filter'.

### R26 · 2 Minor · The filter placeholder fails contrast in dark mode
- **Element:** Build › filter field placeholder, dark scheme, 1536×864
- **Evidence:** Confirmed
- **Problem:** The placeholder uses the browser default colour #757575 on the dark field #221f1d, which is 3.56:1, below 4.5:1. It is the only hint of what can be filtered.
- **Principle:** Contrast (minimum) [WCAG-1.4.3]
- **Fix:** Set .bl-bar input::placeholder { color: var(--on-surface-variant) }, which is at least 4.5:1 in both schemes, and check it with inspect in dark.

### R27 · 2 Minor · Other people's changes is one flat list with an unexplained order and no structure for 1,826 rows
- **Element:** Build › 1.88 build 3 and 1.87 RC 1 › Other people's changes list, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** Rows are sorted by PR number, but their dates jump (Dec 1, Nov 30, Dec 2…). On 1.87 RC 1, built Dec 1 at 11:30 AM, rows show 'Dec 2' merges, which can't be in that build. There's no grouping, sort control or section headers for 1,826 rows. The 'Touches your files' toggle and file note appear only on 1.88 build 3, not on RC 1, although #2287 touches T812's file. The owner asked to 'handle this properly' for this list.
- **Principle:** Owner's note on Other people's changes; Recognition rather than recall [NNG-H6]; Flexibility and efficiency [NNG-H7]; Consistency [NNG-H4]
- **Fix:** Sort by merge date, newest first, with sticky day headers ('Dec 1 · 214'), or group by area or author with counts and fold them like Your tasks. Make merge dates fall at or before the build time. Show the touch chip on every build that has touches data, and the file note on each matching row.

### R28 · 2 Minor · The side column comes after every list row in tab order
- **Element:** Build › aside (Bits on, Also released as, Where it came from, CI run), keyboard, 1536×864
- **Evidence:** Confirmed
- **Problem:** The aside is after the list in the DOM. Keyboard users have to tab through 38 to 412 rows (more as pages load) to reach 'Also released as' or the CI run link, and inspect flags a focus-up jump when they get there.
- **Principle:** Focus order [WCAG-2.4.3]; Bypass blocks [WCAG-2.4.1]; desktop pane navigation [MS-KBD]
- **Fix:** Put the aside before the list in the DOM and keep it visually on the right with grid-area, or make the list one tab stop (roving tabindex with arrow keys) and mark the aside as <aside aria-label="Build facts"> so F6 or landmark navigation reaches it.

### R29 · 1 Cosmetic · Folded and open goal groups carry over between builds
- **Element:** Build › Your tasks › goal groups (state key bg:${scope}:${goal}), 1.88 build 3 → 1.87 RC 1, Everything scope
- **Evidence:** Confirmed
- **Problem:** Opening Push notifications on 1.88 build 3 leaves it open on 1.87 RC 1, whose groups are different. Each build should open in its default state.
- **Principle:** Consistency [NNG-H4]
- **Fix:** Key the fold state by build id as well: `bg:${build.id}:${sc}:${g}`.

### R30 · 1 Cosmetic · Your tasks rows repeat noise, and group counts sit far from their names
- **Element:** Build › Your tasks › goal group header and rows, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** Group headers put the count at the far right ('Offline sync ……… 14'), away from the name. 'Furthest: this build' repeats on nearly every row. Group headers don't stick while scrolling a long group, so in a very long list people lose track of which group they're in.
- **Principle:** Grouped by space [SEC-2]; Everything earns its place [SCR-5]
- **Fix:** Put the count straight after the name ('Offline sync · 14'). Show 'Furthest' only when it differs from this build. Make the .bg header position: sticky; top: <bar height> so the group name stays in view.

## What works

- The CI run link spacing the owner flagged is fixed: '#5521' now starts at the same x as the other values in the facts list.
- Promotion wording answers the owner's line-page question: 'Promoted to 1.87 RC 1', 'From 1.87 build 4' and 'Was 1.86 RC 2 · from 1.86 build 6', and the build page's 'Also released as' links to the promoted build.
- The tabs show counts and move with the arrow keys. The scope menu opens from the keyboard and Escape returns focus to it. The touch chip exposes aria-pressed. A filter with no match offers 'Clear the filter', and Escape clears it.
- Your tasks is grouped by goal with the label above the members (LESSONS L1), and paging is designed in. R14 is resolved: T809 now shows only in Everything. No light-mode contrast failures on the in-scope screens, and every small target passes 2.5.8 by spacing.

## Not checked

- Port mismatch: the brief named --port 9475, but the locked shell only allows --port 50917, so I used 50917.
- R10 and R12, which stay open by choice.
- Real paging and loading: the skeletons and 'Show N earlier' are stubs, and server-side search can't be tested.
- Presets laptop-hd, macbook, desktop-fhd, snap-half, mac-half and browser were not each inspected; I measured 1536×864, 2560×1440 and 720×480.
- Dark mode on the 1.87 RC 1 build page; dark mode was measured on 1.88 build 3 and the overview.
- The empty-tab texts ('None of your tasks…', 'Only your tasks…'), because no canvas state reaches them.
- Line · desktop and the Find screens were not walked again.
- The composition audit script (audit.mjs) wasn't run, because the locked shell allows only drive.mjs open/do with inline steps; composition was judged from screenshots and inspect.
- VoiceOver output, including the aria-busy tails, tab counts and fold state.
- Native window chrome, the macOS menu bar, motion and reduced motion; the PR and CI links only show stub toasts.
- Out of scope, seen in passing: at 200% text the collapsed sidebar's count badges cover their icons. Below 760px the aside sits above the tabs. The empty state still shows the full data. The loading column starts on a different left edge from the loaded page.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
