## Verdict

iPhone, touch, portrait and landscape. Reviewed on the local canvas with real taps, typing, wheel and keys at 375×667, 393×852, 430×932, 667×375 and 852×393, plus 320×568 at 200% text, in light and dark, with goals of 3, 42 and 100 tasks. First impression: organised. The goal's state leads, tasks that need the owner come first, finished work folds, and the find and filter row is one quiet line. Six findings: 0 catastrophes, 1 major, 4 minor, 1 cosmetic. The top problem is find: it says \"No task matches\" for words that are visible in task titles, such as \"wi-fi\" and \"app's\". The other gaps appear in long goals: the find and filter controls scroll away, and a filtered list of 55 done tasks loses its wave navigation.

## Findings

### R1 · 3 Major · Find misses words that are in the task titles
- **Element:** Goal › Find a task › results, 393×852, 42 tasks
- **Evidence:** Confirmed
- **Problem:** Caused by this round for the goal's find; the approved Search has the same hyphen fault (already there). Typing "wi-fi" says no task matches, though a title contains "Wi-Fi". "app's" with a straight apostrophe finds nothing, though titles contain "app’s". "phone" gives 15 results and leaves out titles that only say "iPhone", because only the start of a word matches. The owner is told a task doesn't exist when it does.
- **Principle:** Match the user's words and prevent errors rather than report a false one [NNG-H2] [NNG-H5] [NNG-H9]
- **Fix:** Normalise the query and the titles the same way: lower-case, turn ’ into ', and split both on the same separators, so "wi-fi" becomes "wi" and "fi". Also match "wifi" by comparing with separators removed. Allow matches inside a word, ranked after matches at the start of a word. Use the same function for Search.

### R2 · 2 Minor · Find and filter scroll out of reach in portrait
- **Element:** Goal › Tasks › find and filter row, portrait, All tasks, scrolled, 42 and 100 tasks
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Under All tasks the row scrolls away. In the 42-task goal with its 39 done tasks open, the filter was about 1,080 px above the screen and the top bar held only Back, the goal's name and Stop all. In the 100-task goal the bar shows the wave button but neither filter nor find. The only magnifier left is the app-wide Search, which can be mistaken for the goal's find. Landscape already keeps the row in view, so the two orientations behave differently.
- **Principle:** Keep options visible and frequent tools in reach [NNG-H6] [NNG-H7] [SEC-8]
- **Fix:** Keep the find and filter row stuck under the top bar in portrait too, as in landscape. It costs about 60 px. At 200% text, where a stuck row takes too much height, put the filter button in the top bar instead.

### R3 · 2 Minor · A long filtered list loses its wave navigation
- **Element:** Goal › Tasks › Done filter, 393×852, 100 tasks in 12 waves
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Done shows 55 rows over about 4,640 px, some five and a half screens. The wave button disappears whenever a filter is on, and the wave headings neither fold nor show a count. Reaching a task in wave 6 means scrolling past every earlier wave. Waiting, with 38 tasks, has the same structure.
- **Principle:** Efficient routes through long content [NNG-H7]; the same thing should work the same way [NNG-H4]
- **Fix:** When a filtered list has more than 12 rows and more than one wave, make its headings the same folding headings as All tasks, each with its matching count, for example "Wave 3 · 9". Start them open. Keep the wave sheet available, listing only waves with matches and their counts.

### R4 · 2 Minor · A task that starts needing the owner leaves the filtered list with no lasting trace
- **Element:** Goal › Tasks › Working filter, live changes, 100 tasks
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Quarry House turned to "Needs you" under the Working filter, stayed two seconds, then left. The header still showed only the earlier Riverside Library question, and the new Needs me count is only inside the filter menu. Someone who looked away for two seconds would not know a second question had arrived.
- **Principle:** Visibility of system status [NNG-H1]
- **Fix:** While a filter other than Needs me is on and more than one task needs the owner, show the number in the goal's status line: "Needs you · 2". Tapping it switches the filter to Needs me. Leave the two-second hold as it is.

### R5 · 2 Minor · Landscape hides which wave the filtered rows belong to
- **Element:** Goal › Tasks › filtered list, 852×393, scrolled
- **Evidence:** Confirmed
- **Problem:** Caused by this round. In portrait the wave heading stays at the top as rows scroll. In landscape only the find and filter row stays, and the task rows don't name their wave. With Done on, several screens of rows give no sign of which wave they are in.
- **Principle:** Recognition rather than recall [NNG-H6]; consistency between orientations [NNG-H4]
- **Fix:** In landscape, while a filter is on, show the wave as a quiet last line on each row, as find results already do ("Wave 7 · Photos"). It doesn't take a second stuck bar from the short screen.

### R6 · 1 Cosmetic · Landscape find cuts titles beside empty space
- **Element:** Goal › Find a task › results with the keyboard up, 852×393
- **Evidence:** Confirmed
- **Problem:** Already there: the rule is shared with the approved Search, and this round reuses it. "Run Phone check on your iPhone and answer it from…" is cut while about 230 px to the right of its status is empty. Titles that differ only at the end are harder to tell apart.
- **Principle:** Use the space available for the primary content [SCR-1] [NNG-H6]
- **Fix:** Let the title column take all the free width and size the status column to its text, aligned right before the chevron. Change it in the shared rule so Search gets it too.

## What works

- The default order answers the question at once: needs you, failed, working, waiting, then done, with long waiting and done groups folded.
- One filter button with a sheet of icon, word and count scales better than a row of chips. It lists only filters that have tasks, and a 3-task goal shows neither filter nor find.
- Leaving and returning is safe: opening a task from the Done filter and going back restores the filter, scroll position and focus. Find keeps its query in the same way.
- An empty filter says "Nothing needs you" and offers "Show all 42 tasks". A search with no match offers "Search everything" and carries the query across.
- A row that stops matching updates its count at once and stays two seconds before leaving, so the list doesn't jump under a finger.
- Measured text contrast passed in the light default and dark Working views, and tap targets met 44 pt in the default view. The filter sheet and find stayed usable at 320 wide with 200% text.

## Not checked

- VoiceOver output, Reduce Motion, haptics and a real iPhone. Status text and focus were checked only in the page.
- The real iOS keyboard, including smart punctuation, autocorrect and dictation, which affects how often R1 happens.
- Landscape at 200% text beyond the opening view.
- The Goal loading and No tasks yet states, and the About and Attachments sections beyond switching between them.
- The composition audit was run only on the find page at 320 wide with 200% text, not on the goal's task list. Composition there was judged from screenshots.
- The API additions, which live in the handoff rather than on the canvas, and the earlier approved canvases, which were not opened side by side.
- The brief named port 9690, but this shell only allowed port 58267, so that one was used.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
