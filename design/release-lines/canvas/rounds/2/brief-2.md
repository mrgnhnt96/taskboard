Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.14.1/shared/input/drive.mjs (use --port 9475). Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/rounds/2/shots/.
Platform and sizes: macOS desktop app, presets laptop-125 (initial) through desktop-qhd, plus the min-window check; limits 720 × 480 to 2560 × 1440.
Screens (unchanged list): Releases; Line · mobile · all channels; Line · mobile · Early access only; Line · desktop · one channel; Your work · mobile; Your work · task panel; Build · 1.88 build 3; Build · 1.87 RC 1; Build · failed nightly; Find · which builds have MOB-412; Find · what's in 1.88 build 3. States: default, loading, empty, down. The sidebar, toolbar and task panel shell are the existing app; the dark bar above the window (Size, Go to, State, Light/Dark, Text, Hit targets, Comment) is review chrome, not part of the app.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/LESSONS.md, /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/redesign/DESIGN.md
This pass checks fixes to findings from the first review of this round (R18–R30 in rounds/2/review-1.md). What changed:
- The build page filter searches the whole scope through the app's background service: a goal name match brings its whole group, and each tab's count reads "N of total" while filtering. The field's placeholder is "Filter"; its accessible name says what it searches.
- Other people's changes are sorted by merge day, newest first, under day headings with counts; "Everything in it" adds a "Before 1.88 build 2" group. Rows still page in.
- With the board down, unloaded rows show "N more load when the board is back" with Try again, instead of skeletons.
- The facts column comes before the lists in reading order (aria-label "Build facts").
- Folded groups are remembered per build; the fold arrow turns; the count sits inside the fold button. Rows say "Furthest: …" only when it differs from this build.
- The header reads "N changes since <previous build>"; Older and Newer step through builds of the same version (1.88 build 3 → 1.88 build 2), and focus goes to the heading after Older or Newer.
- Switching tabs scrolls the list back so the tab bar sits at the top. Below 560px of window height the tab bar scrolls away instead of sticking.
- The Releases overview: project rows are headings, build names are bold, an unused channel says "Not used" and an empty column says "None".
The fix diff: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/rounds/2/fix-1.diff.
Scope: the changes above, at every size, text scale and scheme they touch. Don't repeat findings from review-1 that these changes don't touch. R10 and R12 from round 1 stay open by choice; R23's line column keeps date order by choice (the line page lists builds as they happened).

Return the review method's report: verdict, findings with ID (start at R31), severity, element, evidence,
problem, principle and fix, then what you couldn't check. Name any problem outside the
scope that you happened to see, but don't go looking for one.
