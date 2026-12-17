Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/design/goal-layout/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/shared/input/drive.mjs. Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/design/goal-layout/rounds/1/shots/.
Platform and sizes: macOS (native GPUI app, transparent title bar with traffic lights), presets laptop-hd, macbook, macbook-15, desktop-fhd, desktop-qhd, snap-half, checks min-window 900×560 and short 1366×600, limits 900×560 min / 2560×1440 max.
Screens: "Goal" (a goal's page, with a task panel docked at the right that a task row opens and × closes); states "Planned · nothing beside", "Running · notes and backlog", "Loading", "Didn't load". The canvas dock, size grips, readout and notes are review chrome, not part of the app. The app's left sidebar is collapsed and not drawn.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/design/LESSONS.md; no THEME.md (colours come from /Users/mrgnhnt96/Development/rust/taskboard/design/goal-layout/theme.css, copied from crates/taskboard-app/src/theme.rs). The app is read-only apart from a few owner-approved actions; the goal's Jira On/Off is one of them.
This round's request, in the user's words, about a screenshot of today's goal page where a "HOW IT RUNS" card (Terminals, Order, When done, Jira tickets On/Off, Devices 35 Show) sat in a column to the right of the goal's header and wave list: "I hate that this takes up so much space and makes the layout wack, can you use ultrahand to redesign this layout please?"
Scope: the whole design.
Still open from the last round: none.

Return the review method's report: verdict, findings with ID, severity, element, evidence,
problem, principle and fix, then what you couldn't check. Mark each finding "caused by
this round" or "already there". Name any problem outside the scope that you happened to
see, but don't go looking for one.
