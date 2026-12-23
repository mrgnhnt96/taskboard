# Build the goal page's filter and find

Waiting for Morgan's approval. Design: https://claude.ai/artifact/MmGiL1cgR5JZpXCNcuy2jm
This revises the task list on the goal page in `../goals`. Everything else on that page stays as `../goals/HANDOFF.md`
says, and Search stays as in `../search`. The source is `filter.js` and `parts.css` beside this file, on the parts of
`../frame`, `../new-work`, `../goals` and `../search`. Where this page and the source differ, the source wins. Tasks
and times are samples (`world-more.js`).

There is no `spec.json` for this flow: check against the source and the artifact. Put the source's `data-uh` names on
the same parts in code (as accessibility identifiers), such as `goal.tasks.find` and `goal.tasks.filter`.

## When it shows
- 12 tasks or fewer: the page as approved before, with no filter and no field.
- More than 12: one row under the tabs, with "Find a task" and the filter button. It replaces the "Wave 8 of 12" row.
- Every task in the same group: the field alone.

## Groups
Each task is in exactly one, so the counts add up to the goal's total.

| Group | Tasks | Empty words |
|---|---|---|
| Needs me | waits for an answer, a design to look at, a step only the owner can do | Nothing needs you |
| Failed or stopped | failed, terminal closed, stopped | Nothing failed or stopped |
| Working | working, starting | Nothing is working |
| Waiting | planned, queued, scheduled, held | Nothing is waiting |
| Done | done, skipped | Nothing is done yet |

The Needs me tab lists failed and closed tasks too, under Stopped. Here they are their own group.

## The menu
- The button opens "Show tasks", a sheet with one row per group and its count. A tap picks and closes.
- Groups with no tasks are left out, except the one that's on.
- The button says the group and its count in the group's colour ("Working 4"). "All tasks" has no count.
- The row stays under the top bar as the list scrolls, and wave headings stop under it. The wave jump is in the top bar, as before.

## All tasks
- In a wave, or in a goal without waves: needs me, failed or stopped, working, waiting, done.
- More than two done fold into "39 done". More than five waiting show four, then "28 more waiting". A wave with nothing but done tasks or nothing but waiting ones doesn't fold these.
- Finished waves fold together, as before.

## With a filter on
- Only matching tasks show, in the goal's order, under their wave's heading. Waves with no match are left out.
- 12 matches or fewer: headings don't fold and have no count.
- More than 12, in more than one wave: headings fold, start open and count the matches ("8 tasks"). The wave jump stays, and its list has only the waves with a match, with the same counts.
- When more than one task needs the owner and another group is on, the goal's status says "Needs you · 2". A tap shows Needs me. One such task is already in the header.
- The list ends with "Show all 100 tasks". An empty group shows its words and the same link.
- The filter stays while the goal's page is open: into a task and back, About, Search and back. A goal always opens on All tasks, so an old filter can't hide a task that needs the owner.

## Find a task
- The field opens at the top with the keyboard, over the page. Cancel goes back to the same place and filter.
- It looks through every task in the goal, whatever the filter. Every typed word has to be in the title or the task's number.
- Titles and typed words are cut up the same way: no capitals, no apostrophes (straight or curly), split at spaces and marks. A title word with a hyphen also counts as one word. So "wi-fi", "wifi" and "app's" all match.
- A typed word matches the start of a word. From three letters it also matches inside one ("phone" finds "iPhone"), and those tasks come after the others.
- Then: needs me, failed or stopped, working, waiting, done. Each result says its wave.
- No match: "No task matches “watch”" and "Search everything", which opens Search with the same words.

## Live changes
- The counts change at once. A row that stops matching shows its new state for two seconds, then closes up. A new match opens in its place in the order.
- The list never jumps: a row that leaves above the top edge leaves the scroll where it was, nothing moves under a finger, and focus goes to the next row.
- VoiceOver hears the task, its new state and the group's count. With Reduce Motion, rows leave without sliding.

## Can't reach a Mac
Filter and find work on what the phone last saved.

## What docs/PHONE-API.md has to add
Today `GET /phone/tasks` takes one `state`, and `goal_row` has counts that overlap.

| Add | Where | Why |
|---|---|---|
| `counts: {needs, stuck, working, waiting, done}`, one group per task, adding up to `total` | `goal` and each of its waves, and the goal's event on the stream | the menu, the button and the wave list |
| `group`, one of those five names | `task_row` | the phone sorts and moves a row by the same rule as the counts |
| `group=`, one or more of the five, with commas | `GET /phone/tasks` with `goal` | a filter; `state` can't ask for failed, closed or stopped tasks, or for planned and queued ones together |
| `q=`, matched on the title and number by the rule in Find a task | `GET /phone/tasks` with `goal` | find by name; `GET /search` has no goal filter |
| `wave=<n>` | `GET /phone/tasks` with `goal` | load a wave when it's opened |
| `goal_filters` in `mac.features` | `mac` | an older Mac doesn't know these; the app hides the row and shows the page as approved before |

- Lists stay paged. Ask for `needs,stuck,working,waiting` first, and for `done` only when it's unfolded or picked.
- `total` in a page is the number of matches ("3 of 42 tasks").
- With two of `group`, `q` and `wave`, a task has to match both.

## Sizes
- 200% text: the filter button and the wave jump go under the field, and the row scrolls away. The top bar then carries the filter button.
- A long group name on a narrow phone: the filter button goes under the field.
- Sideways: the top bar scrolls away and the row stays at the top, with the wave jump at its end. With a filter on, the jump also shows for a short list in more than one wave.

## Search has the same fault
The approved Search can't find "wi-fi" or "app's" either. Use one matching rule for both.

Not tested in the design: VoiceOver, haptics and a real iPhone.
