Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/goal-layout/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/shared/input/drive.mjs. Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/goal-layout/rounds/4/shots/.
Platform and sizes: macOS (native GPUI app, transparent title bar with traffic lights), presets laptop-hd, macbook, macbook-15, desktop-fhd, desktop-qhd, snap-half, checks min-window 900×560 and short 1366×600, limits 900×560 min / 2560×1440 max.
Screens: "Goal" (a goal's page, with a task panel docked at the right that a task row opens and × closes); states "Planned", "Running", "Loading", "Didn't load". The canvas dock, size grips, readout and notes are review chrome, not part of the app. The app's left sidebar is collapsed and not drawn.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/LESSONS.md; no THEME.md (colours from design/goal-layout/theme.css). The app is read-only apart from owner-approved actions; the owner has now asked for the terminal count to be changeable here (note below). Jira and the other run facts stay read-only.
This round's request, the owner's notes in their words: on "Outcome not met · 1 miss" (it sat after the counts on the progress line, opening a menu of misses), "Can we move this to a tab next to tasks?"; on the counts "0 of 11 done · 11 planned", "Can we drop 11 planned?" and "Do we need \"done\" after 0 of 11?". Now Tasks and Outcome are tabs at every width (the side sections join them below 1180 px), and the counts read "0 of 11" / "2 of 11 · 3 working · 1 in review".
Scope: the changes in /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/goal-layout/rounds/4/round-4.diff and what they touch.
Still open from earlier rounds: R6 of round 2 (about 300 px of empty background at 2560 with the panel open), not fixed on purpose. Last round's report: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/goal-layout/rounds/3/review-1.md.

Return the review method's report: verdict, findings with ID, severity, element, evidence,
problem, principle and fix, then what you couldn't check. Mark each finding "caused by
this round" or "already there". Name any problem outside the scope that you happened to
see, but don't go looking for one.
