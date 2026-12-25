# Design lessons

What this project's owner has taught the ultrahand skills. Every skill reads this before
it starts. Format: ultrahand `shared/learning/README.md`.

## L1 · grouping · 2026-11-03
- **Rule:** Put a group's label (a task's ref and title) above its members, and indent the members under it; never name the group after its members.
- **Why:** With the task caption below its files, the owner couldn't tell which task the files belonged to ("Are these 3 part of T231?").
- **Applies to:** all
- **From:** the owner's correction on the goal page's Attached concepts (concept A)

## L2 · navigation · 2026-11-03
- **Rule:** Don't use tabs or a segmented control to switch between waves, or any set that grows with the goal; use a pop-up menu instead.
- **Why:** Goals can have many waves, so the tabs get very long.
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's correction on the goal page's Attached concepts (concept B)

## L3 · navigation · 2026-12-03
- **Rule:** A filter over a set whose size varies (channels, lines) is a pop-up menu, hidden when there's only one option; when the content would leave white space at the side, lay the set out as a grid of columns instead.
- **Why:** On channel tabs the owner asked "If there's only one, why would we show them? If there's seven, this would be really full." and on a single list: "we could do a grid system because there's a ton of white space to the right."
- **Applies to:** desktop, tablet, review
- **From:** the owner's notes on the release-lines layout options (concepts A and C)

## L4 · content · 2026-12-17
- **Rule:** Don't show the device pool on a goal (or any per-goal or per-project page); devices are global config.
- **Why:** "I don't want to see devices anymore, this is more of a global config, not per project"
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's note on the goal page's How it runs popover (design/goal-layout, round 1)

## L5 · editing · 2026-12-17
- **Rule:** A goal's run settings (order, when done, Jira tickets) are shown read-only; they change through Claude or the CLI, never a control in the app. The one exception is the terminal count, which a small popover on the run line changes (owner, 2026-12-17: "What if we had a small pop up that I could change this?").
- **Why:** On the Jira On/Off switch: "I shouldn't be able to change this here, this should be through claude/cli only"
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's note on the goal page's How it runs popover (design/goal-layout, round 1)

## L6 · content · 2026-12-17
- **Rule:** A tooltip explains what the thing means or does ("Each wave starts once the one before it is done"), never where it's set or that it can't be changed here.
- **Why:** "The tooltips should be helpful, not 'set through claude or cli'"
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's note on the goal page's run line (design/goal-layout, round 2)

## L7 · layout · 2026-12-17
- **Rule:** Don't repeat what the breadcrumbs already say (ref, project) in a row of its own; put the page's actions on the breadcrumb row instead of spending a row on them.
- **Why:** "Why didn't we get rid of these? They are in the breadcrumbs, and these are causing so much space to be lost" and, on Start, "This could move inline with the breadcrumbs"
- **Applies to:** desktop, tablet, review
- **From:** the owner's notes on the goal page header (design/goal-layout, round 2)

## L8 · layout · 2026-12-17
- **Rule:** When a side column has no room beside the main content at a narrow window, make its sections reachable near the top (tabs beside the main list), not stacked far below it.
- **Why:** "How do I see this stuff while we have a small window?"
- **Applies to:** desktop, tablet, review
- **From:** the owner's note on the goal page's side column at 1376×900 (design/goal-layout, round 2)

## L9 · content · 2026-12-17
- **Rule:** Progress counts say only what the bar can't: "2 of 11", not "2 of 11 done · 11 planned"; drop words and counts the reader can infer.
- **Why:** "Can we drop 11 planned?" and "Do we need \"done\" after 0 of 11?"
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's notes on the goal page's progress line (design/goal-layout, round 3)

## L10 · forms · 2026-12-23
- **Rule:** Don't write on ruled lines (a label, an empty gap and an underline per field). Put a page's text fields on one soft card, each label small inside it, and let the last field fill the space down to the buttons.
- **Why:** "I think that these text inputs look terrible"
- **Applies to:** mobile, tablet, desktop, review
- **From:** the owner's note on New task's Title field (design/phone/new-project, round 1)

## L11 · navigation · 2026-12-24
- **Rule:** On the phone, a row's second action is a three-dot button, and the short details behind it open in a bottom sheet, not on a page of their own. A sheet opened from a sheet takes its place, with Back.
- **Why:** On a word button, Open, that led to a page: "Can we make this 3 dots? And what if it opened a bottom sheet instead of a screen?"
- **Applies to:** mobile, review
- **From:** the owner's note on the Macs sheet (design/phone/mac-access, round 1)

## Plugin feedback
- 2026-12-25 · handoff `flutter/uh_measure.dart` · false section order misses: a section that starts off screen isn't in the first pass's semantics, so it keeps its parent's place. Take the order from a viewport high enough for the whole page · open
- 2026-12-25 · handoff `diff.mjs` · the dark runs passed while `uhScreen` drew the light colors (the app reads the phone's setting, not `themeMode`). Set the test's platform brightness, and miss when dark looks like light · open
