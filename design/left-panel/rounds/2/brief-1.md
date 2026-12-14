Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-2/design/left-panel/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/shared/input/drive.mjs. Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-2/design/left-panel/rounds/2/shots/.
Platform and sizes: macOS (native GPUI app, transparent title bar with traffic lights inside the left panel), presets laptop-hd, macbook, macbook-15, desktop-fhd, desktop-qhd, snap-half, checks min-window 900×560 and short 1366×600, limits 900×560 min / 2560×1440 max.
Screens: "Needs you", "Goal"; states "Default · 6 goals", "Many goals · 14", "All clear", "Problem". The canvas toolbar, size grips, dock and notes are review chrome, not part of the app. The right-hand page column is today's app, shown for context.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/design/LESSONS.md; no THEME.md (colours come from /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-2/design/left-panel/theme.css, copied from crates/taskboard-app/src/ui/theme.rs).
This round's request, in the user's words: "Can we add a filter for projects? I also want to see the project for the goal, so I don't have to click through each one". The owner had approved the left panel from the last round ("cool, the left panel looks good"). A goal can belong to more than one project (shown as "addison + purah"). The app is read-only; a view filter is not a mutation.
Scope: this round's diff, /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-2/design/left-panel/rounds/2/round-2.diff: the project filter button and its menu above the active goals (with an × to clear it, remembered between launches), the project name at the start of each goal row's second line (hidden while a filter is on), the shorter status words and the "done/total" count beside a shorter bar, and the right-click item "Show only <project>". Check them in every state, at the minimum and short windows, in dark mode and at 200% text, and by keyboard (Down arrow opens the filter menu; arrows, Enter, Esc, Tab).
Still open from the last round: none. Last round's report is /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-2/design/left-panel/rounds/1/review-1.md.

Return the review method's report: verdict, findings with ID, severity, element, evidence,
problem, principle and fix, then what you couldn't check. Mark each finding "caused by
this round" or "already there". Name any problem outside the scope that you happened to
see, but don't go looking for one.
