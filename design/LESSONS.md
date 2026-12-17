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
- **Rule:** A goal's run settings (terminals, order, when done, Jira tickets) are shown read-only; they change through Claude or the CLI, never a control in the app.
- **Why:** On the Jira On/Off switch: "I shouldn't be able to change this here, this should be through claude/cli only"
- **Applies to:** desktop, mobile, tablet, review
- **From:** the owner's note on the goal page's How it runs popover (design/goal-layout, round 1)
