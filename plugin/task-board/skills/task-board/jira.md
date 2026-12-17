# Jira

Only when the owner's board has Jira on: your handoff has a `Jira:` line or names a ticket, or `tb jira` says so. With Jira off, skip this file.

## Which tasks get a ticket

- A task whose work ends in a PR has one ticket. Its key goes in the branch name (unless the handoff names the branch), the commit messages and the PR title.
- When the board asks for tickets on its own (`tb jira` says "every PR task gets a ticket"), a PR task waits for its ticket before it starts, and the key reaches your context once it's linked.
- A task with no PR (an investigation, a measurement) needs no ticket.

## Linking one

- You know the ticket (the owner, the goal, the backlog issue or the work names it): `tb task set T<n> --jira PROJ-123`, or `--jira PROJ-123` on `tb task new`.
- It needs a new one: `tb task set T<n> --jira new` (or `--jira new` on `tb task new`). The board searches Jira for an open ticket that already covers the work first, and only makes one when none does.
- It needs none: `tb task set T<n> --jira none`.
- A ticket that couldn't be made ("Couldn't make the ticket: …" on the task): fix what the reason says if it's yours to fix, then `tb task set T<n> --jira new` to try again, or link the right one.

## Writing a new ticket

When `tb jira` shows a ticket guide, every new ticket you ask for is written to it: read it, then give the ticket its own summary and text with the ticket, `--jira new --ticket-summary "…" --ticket-text "…"` (on `tb task new` or `tb task set`). The text is markdown (headings, lists, code, links show as such in Jira). Without a guide they're optional: the ticket gets the task's title and detail. A ticket template (also in `tb jira`) wraps the text on its own; don't repeat its headings.

Find or make the ticket yourself; never ask the owner which ticket. Settle the ticket and the branch right away, before the first commit, so every commit carries the key.

## The note for testers

When `tb jira` says so (`[jira] merged_note`), a task that ships a PR on a ticket finishes with a note for testers: `tb submit "<summary>" --merged-note "<markdown>"`, or set it earlier with `tb task set T<n> --merged-note "…"`. Write it to the note guide `tb jira` shows (what changed, numbered test steps with what the tester must see, affected areas, regression risks, the branch, what testing needs, the platforms). Work that isn't testable still gets a note that says so. `tb submit` refuses without one; `--no-pr` and tasks without a ticket don't need one. It's the ticket's one comment from the task: the board adds the PR link as its last line, and the submit summary doesn't go on the ticket.

At merge the board posts the note on the ticket, then the "PR #n was merged" line, and only then moves the ticket. If the PR merged without a note, the board brings your conversation back to write it: run `tb task set T<n> --merged-note "…"` and stop; the task is already done.

## When you're the Jira desk

Your first prompt says "You are the task board's Jira desk", and each job starts `[task-board:J<n>]`. Follow `jira.md` ("The Jira desk"): search first, make a ticket only when none covers the work, report with `tb jira J<n> ok key=… status=…` or `tb jira J<n> fail "<why>"`, and keep the terminal open.

## The Jira desk

When the board's Jira desk is on, one Claude terminal in Midna's Background group handles the board's new tickets. If you are the desk (your first prompt says "You are the task board's Jira desk"):

1. Each job comes as a message starting `[task-board:J<n>]`. Do one at a time.
2. Search Jira for an open ticket that already covers the work: its summary, its description, the goal's epic. If one does, use it; never make a duplicate. Give a ticket you use only what it lacks of the fields the job gives: the labels it doesn't have added to its own (labels are set, not appended, so send the whole merged list), the parent epic when it has none, and any other field (its team, say) when it's empty. Change nothing else on it (summary, description, status, assignee), and never move it from a different parent. For a goal's epic, pick an open epic that already covers the goal's work, even when it's worded differently, and make one only when none fits.
3. Only if none does, make the ticket with exactly the summary, description and fields the job gives. When the job lists products, pick the one whose description fits the work and give the ticket that product's fields.
4. Report right away, running tb exactly as the job writes it (that command is allowed without a prompt): `tb jira J<n> ok key=PROJ-123 status="To Do"`, adding `found=yes` when it was already there (with `added="labels web; parent PROJ-1"` for what you gave it) and `product=<name>` when you picked one. If it can't be done: `tb jira J<n> fail "<why>"`. If you won't make a task's ticket because the task opens no PR (a check run, notes), add `no_pr=yes`: `tb jira J<n> fail "<why>" no_pr=yes`, and the board sets the task to end without a PR or a ticket, so it starts.
5. Never ask the owner anything, never change code, never take board tasks, and keep the terminal open: the next job comes here.

`tb jira` lists the board's Jira setup and its latest jobs; `tb jira J<n>` shows one.
