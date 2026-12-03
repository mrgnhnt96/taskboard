## Verdict

This is a macOS desktop app with pointer and keyboard. I reviewed it at laptop-125 (1536×864), desktop-qhd (2560×1440) and the 720×480 minimum window, in light and dark, at 100% and 200% text, and in the default, empty and down states. I had the canvas build and fix-1.diff, drove the build with real mouse and keyboard input, and measured with `inspect`. The brief gave port 9475, but this shell only allows 60267, so I used that. Of the 11 findings in scope, 9 are resolved (R1, R2, R3, R4, R6, R8, R9, R11, R13). R7 is mostly resolved: the track now has 3.3:1 contrast in both schemes, but nothing on screen says what it means. R5 is only partly fixed: at the minimum window each channel now shows 2 builds instead of 5, but the channels still stack Nightly first, so Official is still about 1.5 screens down. Blurred, the screens still read as calm and organised. The EA-filtered Your work view now does what the owner asked: it has a Furthest column ("Official · 1.87 RC 1") and a collapsed "Not in early access yet · 3" group. `inspect` found no contrast failures in light or dark on the changed screens, and every small target passes 2.5.8 by spacing. Two fixes brought in new problems. The R2 fix counts T809 as "yours" on both the 1.88 build 2 and 1.88 build 3 cards. That conflicts with the owner's rule that a task belongs to one release per channel, and with Your work, which puts T809 in 1.88 build 2. The R6 fix put a check in every reached cell, so in the all-channels table the furthest build is now marked only by bold text. Still open from last round, not re-rated: R10 ("Bits on" is still the heading on the build page) and R12. Counts: 0 Major, 4 Minor, 2 Cosmetic. The top remaining problem is R5: Official is still the furthest-away channel at the minimum window. Out of scope, seen in passing: at 200% text the collapsed sidebar's count badges cover their icons, and below 760px the build page puts its side column (Bits on, Where it came from) above Your tasks.

## Findings

### R5 · 2 Minor · At the minimum window the channels still stack Nightly first, so Official sits about 1.5 screens down
- **Element:** Line (mobile, all channels) › Builds › channel grid, 720×480 min window (pane under 760px), light, default
- **Evidence:** Confirmed
- **Problem:** The fix caps each channel at 2 cards, with a narrow "Show N earlier" button. But the grid is still one 632px column ordered Nightly beta, Early access, Official. The Official heading is about 620px into a pane only about 430px tall, so the channel people check most is still below the fold, and the stages still can't be compared side by side.
- **Principle:** Narrowing keeps the order [SCR-6]; Frequent in view, rare behind [SEC-8]
- **Fix:** In the @container lp (width < 760px) rule, either keep grid-template-columns: repeat(3, minmax(0,1fr)), show only the newest card in each channel and use B.short ("nightly run 1234") for its name, or keep one column and reverse it (Official, Early access, Nightly beta) with order: -1 on the official section, so the shipped state comes first.

### R14 · 2 Minor · After the R2 fix, a carried task counts as "yours" on two Early access builds
- **Element:** Line › Early access column › 1.88 build 3 card ("4 yours") and 1.88 build 2 card ("1 yours"); Find › what's in 1.88 build 3 ("4 yours"); Your work table (T809 → 1.88 build 2)
- **Evidence:** Confirmed
- **Problem:** nYours() now adds b.carried, so T809 is counted on build 2 and again on build 3: 5 "yours" across EA cards for 4 tasks. Your work and the owner's rule (one release per channel) both put T809 in 1.88 build 2. The nightly cards don't count carried tasks; run 1234 says "1 yours" although it surely contains the run 1225 tasks. The count means different things on different cards.
- **Principle:** One fact, one place [SEC-7]; Consistency [NNG-H4]; owner's channel model
- **Fix:** Count only tasks whose build in that channel is this one: the card shows "3 yours". On the build page, set the header to "Your tasks 3" and move T809 into a quiet sub-group "Also in this build · 1" with its existing "first in 1.88 build 2" note. Or, if carried tasks should count, write "3 yours + 1 carried" on the card and in Find, and add carried tasks to every build that contains them, nightlies included.

### R15 · 2 Minor · All-channels Your work table marks the furthest build only by bold text
- **Element:** Your work (all channels) › task table › reached cells, 1536×864 light and dark (also Your work · task panel)
- **Evidence:** Confirmed
- **Problem:** R6 now puts a check in every reached cell, which fixes the meaning of ✓. But the furthest cell differs only by font weight ("1.87 RC 1" bold, "1.88 build 3" regular), and nothing on screen explains it. The task panel says "Furthest" in words. The owner explicitly asked to see each task's furthest channel, and in a 5–7 row table bold alone is easy to miss.
- **Principle:** Visibility of system status [NNG-H1]; Consistency [NNG-H4]; Recognition rather than recall [NNG-H6]
- **Fix:** Add the panel's .far-l label after the bold cell ("1.87 RC 1  Furthest", --fs-label, --on-surface-variant), or give the table a narrow trailing "Furthest" column, as in the filtered view, so both views say it in words.

### R16 · 2 Minor · Build page facts overlap at 200% text
- **Element:** Build › 1.88 build 3 and failed nightly › Where it came from › dl.kv (Branch, Commit), 720×480, 200% text, light
- **Evidence:** Confirmed
- **Problem:** `inspect` reports dt "Branch" overlapping dd "release/1.88", and dt "Commit" overlapping its value; the screenshot shows "Branchrelease/1.88" run together. The label column is fixed-width and doesn't grow with the text. I saw this while checking the R11 tag fix in the same list.
- **Principle:** Resize text [WCAG-1.4.4]
- **Fix:** Make the kv grid's label column max-content (grid-template-columns: max-content minmax(0,1fr) with column-gap: var(--s3)), or stack dt over dd below 480px of pane width.

### R7 · 1 Cosmetic · Progress track is now visible but still doesn't say what its three dashes are
- **Element:** Your work list (<760px), Not in early access yet rows, Build page › Your tasks › .trk
- **Evidence:** Confirmed
- **Problem:** Contrast is fixed: off segments are 3.29:1 in light (#8c867a on #f6f4ef) and 3.36:1 in dark (#6f6a61 on #171615), and the on segments are taller. But a pointer user still sees no legend or tooltip; only the aria-label ("Reached Nightly beta, Early access") explains it.
- **Principle:** Recognition rather than recall [NNG-H6]
- **Fix:** Add title="Nightly beta ✓ · Early access ✓ · Official –" to the .trk span (the same text as its aria-label), or drop the track where the "Furthest:" text sits next to it.

### R17 · 1 Cosmetic · Unbuilt strip on the Releases overview is spaced the same as the gap to the next line
- **Element:** Releases › studio card › mobile row › "In no build yet · 3 changes" strip, 1536×864, light
- **Evidence:** Confirmed
- **Problem:** R9 is fixed: the strip is under mobile and indented, and Official shows 1.86 with 1.87 RC 1 as a prerelease. But the gap from mobile to the strip and from the strip to desktop are both about 4px. Only the indent says which line the strip belongs to.
- **Principle:** Grouped by space [SEC-2]; LESSONS L1
- **Fix:** Keep gap: var(--s1) inside each .rel-lines > li and set the gap between list items to var(--s3) (12px), so mobile and its strip read as one group.

## What works

- R1: under the Early access filter, Your work now has a Furthest column ("✓ Official · 1.87 RC 1" or "This channel") and a collapsed "Not in early access yet · 3" group with each task's furthest build. "Next nightly" now shows only in the Nightly column.
- R3 and R4: right-click, Shift+F10 and the ContextMenu key all open the same build menu on cards and one-channel rows. The menu is named with the display name ("1.88 build 3") and opens with focus on Open. Escape returns focus to the card or row that opened it.
- R8: the failed nightly lists its 4 changes under "Was in it · None of yours". R11: the tag now breaks after "_" and "-". R13: the Others' changes meta row is now aligned on its text baseline.
- No text-contrast failures on Releases, Line, Your work, the task panel, Build or the failed build, in light or dark.

## Not checked

- Brief mismatch: the brief named --port 9475, but the locked shell only allows --port 60267, so I used 60267.
- R10 and R12, which the brief lists as still open. I saw "Bits on" still on the build page; I didn't measure R12 again at 2560×1440.
- Line · desktop · one channel and the Find screens were not walked again; only the shared code paths (menus and the yours count in Find) were checked.
- The loading state on the changed screens. I checked empty and down only by reading their text, and down on Releases by screenshot.
- The composition audit script (audit.mjs) wasn't run; composition was judged from screenshots.
- Screen reader output (VoiceOver), including how the Furthest column, the Not-in-EA group's aria-expanded state and the role=img track are announced.
- Native window chrome and the macOS menu bar. Real devices, motion and reduced motion.
- Stubs: the "Show N earlier" buttons, the CI run links and the PR links only show toasts.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
