# Build the phone's goals, tasks, search and backlog

Approved by Morgan on 2026-12-22. Design: https://claude.ai/artifact/XWn96wf83xaC45z3m1hXdd (version 1797957230-a631).
The source is `sections.html`, `parts.css`, `app.js` and `world.js` beside this file, on the shared parts in
`../frame/screen.html`. Rules and parts are in `../THEME.md`, values in `../theme.tokens.json`. Where this page and the
source differ, the source wins. Goal names, tasks and times are samples (`world.js`).

There is no `spec.json` for this flow: check against the source and the artifact. Put the source's `data-uh` names on
the same parts in code (as accessibility identifiers), such as `goal.tasks.jump` and `task.pr`.

## Goals
- Groups, in order: Stuck, Running, Ready to start, Finished. An empty group doesn't show.
- Stuck: needs you, design ready, failed, terminal closed, review stop. Running: working, starting, held, paused.
- A goal that hasn't been run but has a task started by hand sits in Running as "1 task working".
- At the usage limit, one line at the top says when work starts again.

## Goal page
- Fixed tabs: Tasks, About, Attachments. Never a tab per wave. Run settings under About are read-only.
- Waves fold; finished ones start folded. Past four waves, "Wave 8 of 12" opens a list to jump by. Once it scrolls away it takes the title's place in the top bar.
- Paused is a second fact: "Failed · Paused" keeps the problem's colour, sentence and button. Starting one task never clears a pause or a review stop; only Resume and Continue do.
- Stop all is at the top right and asks first.

| State | Second button | Main button |
|---|---|---|
| Needs you | Pause | Answer |
| Design ready | Pause | See the design |
| Failed | Pause | See what failed |
| Terminal closed | Pause | Restart (Face ID) |
| Held | Pause | Run now anyway (Face ID) |
| Working, starting | Pause | none |
| Paused | none | Resume (Face ID) |
| Review stop | none | Continue |
| Ready | Run later | Run now, or Run the rest (Face ID) |
| Scheduled | Change time | Run now, or Run the rest (Face ID) |

When a goal with a problem is paused, Resume (Face ID) takes Pause's place.

## Task page
- Stop is at the top right and asks first. A stopped task says so in its history.

| State | Second button | Main button |
|---|---|---|
| Needs you | none | Answer |
| Design ready | none | See the design |
| Failed | Go on without it (Face ID) | Try again (Face ID) |
| Terminal closed | Go on without it (Face ID) | Restart (Face ID) |
| Stopped | Start again (Face ID) | Resume (Face ID) |
| Skipped | none | Start again (Face ID) |
| Held | none | Start now anyway (Face ID) |
| Scheduled | Change time | Start now (Face ID) |
| Planned, queued | Start later | Start now (Face ID) |

A planned task that waits for another has no buttons; the page says what it waits for.

## Start times
- One sheet sets, changes and removes the time. The time in use has the tick. The wheel opens on it, or on the next quarter hour.

## Backlog and search
- The word is Drop, never Close. Each drop has its own Undo, and dropped items can be reopened from "Dropped today".
- Search groups results by kind and shows recent searches when empty.

## Can't reach a Mac, and refusals
- Actions go off; the way to read a question or a design stays on as a second button.
- A refused action says what didn't happen and offers that same action again (`FAIL` in `app.js`). If it was already done elsewhere, it says so (`ELSE`).

## Sizes
- Sideways: an item's buttons sit beside its title, a message is one line under the header, and results above the keyboard are one line each.
- 200% text: the top bar and buttons stay on screen with their words held to 22 px. Sideways, only the main button stays.

## Settle before building these
- Resume a stopped task where it left off, apart from Start again: no phone route for it was confirmed.
- Keep a goal paused while one of its tasks runs: not confirmed on the Mac.
- Reopen a dropped backlog item from the phone: no route yet (B3088).

Not tested in the design: VoiceOver, haptics, motion and a real iPhone.
