Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.14.1/shared/input/drive.mjs (use --port 9475). Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/rounds/2/shots/.
Platform and sizes: macOS desktop app, presets laptop-125 (initial) through desktop-qhd, plus the min-window check; limits 720 × 480 to 2560 × 1440.
Screens: Releases; Line · mobile · all channels; Line · mobile · Early access only; Line · desktop · one channel; Your work · mobile; Your work · task panel; Build · 1.88 build 3; Build · 1.87 RC 1; Build · failed nightly; Find · which builds have MOB-412; Find · what's in 1.88 build 3. States: default, loading, empty, down. The sidebar, toolbar and task panel shell are the existing app; the dark bar above the window (Size, Go to, State, Light/Dark, Text, Hit targets, Comment) is review chrome, not part of the app.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/LESSONS.md, /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/redesign/DESIGN.md
This round's request, in the user's words, as notes pinned on the earlier version:
- Build page, Your tasks: "This list is going to be humungeous, we have to account for that"
- Build page, Other people's changes: "This has the potential to be even bigger, we have to make sure that we handle this properly"
- Build page, CI run link: "This has bad spacing to the left"
- Line page: "What does it look like when a release is promoted? Or what if a release is brought into a different named release? Is there a way we can account for that?"
- Releases overview: "I do NOT like how this looks"
What changed: the build page now has two tabs (Your tasks, Other people's changes) with counts, a scope picker (New since the previous build / Everything in it), a filter field, goal groups that fold (open in New, folded in Everything), a "Touches your files" toggle on the other tab, rows that load in pages from the app's background service (shown as skeleton rows "Loading N more"), and a no-match state with "Clear the filter". 1.88 build 3 holds 38 of the owner's tasks and 164 other changes new since 1.88 build 2, 412 and 1,826 in all. Builds made from the same commit are linked: "Promoted to 1.87 RC 1" on 1.87 build 4, "From 1.87 build 4" on 1.87 RC 1, "Was 1.86 RC 2 · from 1.86 build 6" on 1.86, an "Also released as" section on the build page, and "first in <build>" on a task row when its first build in a channel has another name. The Releases overview is now one table: a row per line grouped by project, columns In no build yet, Nightly beta, Early access, Official; under 760px it becomes a list. The full change is in /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-3/design/release-lines/canvas/rounds/2/change.diff.
Scope: the Releases overview, the build pages (1.88 build 3 and 1.87 RC 1, both tabs, both scopes, filter, touch toggle), the line page's promotion text, and every size, text scale and scheme those touch. Findings R10 and R12 from round 1 stay open by choice.

Return the review method's report: verdict, findings with ID, severity, element, evidence,
problem, principle and fix, then what you couldn't check. Name any problem outside the
scope that you happened to see, but don't go looking for one.
