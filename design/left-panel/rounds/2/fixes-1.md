# Round 2 fixes

Request: a project filter, and each goal's project on its row. Review: 10 findings (1 major), all caused by this round; all fixed.

| ID | Fix | Checked |
|---|---|---|
| R1 | The filter narrows only "In progress". Goals waiting on you always show, so the list agrees with the Needs you badge after a relaunch. | purah set, reloaded: G349, G341, G344, G345 still listed |
| R2 | The open goal stays in the list whatever the filter. | filter rule includes openRef |
| R3 | Right-click lists one "Show only <project>" per project of the goal. | G338: Show only addison, Show all projects |
| R4 | A project already filtered becomes "Show all projects" (no disabled item); roving focus skips disabled items. | menu labels above |
| R5 | Status is never cut; the project name truncates first. | 900×560 Problem: no cut on status |
| R6 | On hover, the count, time and separator use --text-2. | CSS |
| R7 | Menu rows grow with text (min-height 28px, 4px padding). | 200% at 1366×600: no item overlaps |
| R8 | While filtered, other projects still show ("+ addison"). | purah: G338 "+ addison · 1 in review" |
| R9 | The filter shows only with two or more projects, or when one is set. | code |
| R10 | Accessible name uses "Asks you" like the row; letters jump in the menu (type-ahead). | "t" → taskboard |

Added for an empty result: "Nothing in progress in <project>" under In progress.
