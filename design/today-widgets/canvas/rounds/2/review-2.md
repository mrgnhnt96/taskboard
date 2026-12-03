review: /Users/mrgnhnt96/Development/rust/taskboard/.claude/worktrees/slot-1/design/today-widgets/canvas/rounds/2/review-2.md · opus · 35 turns · 209s · $1.40, first turn 0 cached / 31734 written · peak 114245
ark, at 100% and 200% text, and in the default and down states. Scope was only the new Run again item in the widget card's ⋯ / right-click menu, on the Days, Failed run and Past day screens. The menu reads cleanly. Run again sits in the right group next to Show last run, it fits at 720×480 by opening upward, it's greyed out on past days and offline, and arrow keys skip it when it's greyed out. The weak part is the run itself. When a run finishes, focus jumps back to the card's ⋯ button even if you've moved elsewhere, and the page scrolls with it. The card also gives no sign that a new run happened. Counts: 0 Catastrophe, 1 Major, 3 Minor, 2 Cosmetic. Top problem: R1, focus is pulled back when a run finishes.

## Findings

### R1 · 3 Major · A finished run pulls focus and scroll back to the card's ⋯ button
- **Element:** Days › side column › widget card (PRs I'm reviewing) › ⋯ button, at 1440×900 and 720×480, light, default state
- **Evidence:** Confirmed
- **Problem:** I chose Run again, then pressed Shift+Tab three times to reach 'Key usage counters' in Done on the day. When the run finished, focus jumped back to 'More for PRs I'm reviewing' and the main pane scrolled back to the card. The timer always sets focusNext. A real command takes seconds, not the prototype's 0.9 s, so the owner will usually have moved on by then. Anyone reading or working elsewhere on the page loses their place.
- **Principle:** Focus should change only when the person asks for it. Moving focus to an element the user didn't act on breaks focus order and user control [WCAG-2.4.3] [WCAG-3.2.1] [NNG-H3].
- **Fix:** In the wrun timeout, drop the unconditional S.focusNext. Restore focus to [data-card=id] [data-act=menu] only if focus is still on that button or on body; otherwise leave focus and scroll alone. Report the result through a live region instead (see R2).

### R2 · 2 Minor · Nothing shows that Run again produced a new result
- **Element:** Days and Failed run screens › widget card header time (w-at) and body after Run again, 1440×900, light and dark
- **Evidence:** Confirmed
- **Problem:** After the run, the PRs card still says 1:38 PM and Open PRs by repo still says 1:30 PM, exactly as before. There's no toast and no announcement: the role=status 'Running…' region is simply removed. On the Failed run screen the card failed at 1:38 PM. After a successful re-run its header shows '1:38 PM' next to the last good value (7), so it reads as if the 1:38 run succeeded. The owner can't tell whether the run happened, or whether fixing gh auth worked.
- **Principle:** Visibility of system status: readouts must update after every way of changing them [NNG-H1]. A status that appears without focus moving must be announced [WCAG-4.1.3].
- **Fix:** When the run finishes, set the card's time to the new run time (e.g. '1:52 PM'). For about 5 s, show 'Just now' in the w-at slot. Keep one persistent, visually hidden aria-live=polite span in each card and write 'PRs I'm reviewing updated at 1:52 PM, 7' into it. When a failed card recovers, also show a toast: 'PRs I'm reviewing ran at 1:52 PM'.

### R3 · 2 Minor · Running state collapses the card and hides the last value, so the page jumps
- **Element:** Days › side column › PRs I'm reviewing while running, 1440×900 and 720×480
- **Evidence:** Confirmed
- **Problem:** While running, the card shrinks from about 360 px to about 130 px ('Running…' plus a skeleton bar), then grows back. The side column reflows, the main pane's scroll position changes (the card ended up cut off at the window bottom after the run), and the value, chart and PR list disappear for the whole run. The failed state keeps the last value visible behind the error, so this state is inconsistent with it.
- **Principle:** Show status without taking away content, and keep layout stable so people keep their place [NNG-H1] [NNG-H4] [SCR-6].
- **Fix:** Keep wBody rendered while running, dimmed (opacity .5, aria-hidden, inert), as the error state does. Put 'Running…' in the header's w-at slot in place of the time. Show progress as a 2 px indeterminate bar along the card's top edge. Keep role=status on the header text. The card's height then doesn't change.

### R4 · 2 Minor · Starting a second run cancels the first card's Running state
- **Element:** Days › PRs I'm reviewing and Open PRs by repo, Run again on both within a second, 1440×900
- **Evidence:** Confirmed
- **Problem:** I ran Open PRs by repo, then PRs I'm reviewing. Open PRs by repo immediately went back to its old value while its run was still going. PRs I'm reviewing then left Running early, when the first card's timer fired. S.running holds one id, so the cards misreport which runs are still going, and Run again re-enables on a card that is still running.
- **Principle:** Each card's status must reflect its own state [NNG-H1].
- **Fix:** Track running widgets per id (a Set, with one timer per id). Clear only that id when its run finishes. Grey out Run again with S.running.has(k).

### R5 · 1 Cosmetic · Greyed-out Run again doesn't say why when offline
- **Element:** Days (down state) › widget ⋯ menu › Run again, 1440×900
- **Evidence:** Confirmed
- **Problem:** Offline, Run again is greyed out with no reason. Elsewhere in the down state, controls blocked by the board being offline carry the title 'The board is offline'. Here the reason has to be inferred from the page's offline indicator.
- **Principle:** The same reason should look the same everywhere [NNG-H4] [NNG-H1].
- **Fix:** When isDown(), label the item 'Run again — board offline', or add title="The board is offline" to match the other offline-blocked controls. On past days, the plain greyed-out item is fine.

### R6 · 1 Cosmetic · Clicking the greyed-out Run again drops focus out of the open menu
- **Element:** Past day › widget ⋯ menu › Run again (greyed out), 1440×900
- **Evidence:** Confirmed
- **Problem:** Clicking the greyed-out item hits the menu itself (pointer-events: none), so the menu stays open but focus moves off it to the page behind. Arrow keys still recover because onKey falls back to the first item. The menus' existing CSS causes this; the new item is the first greyed-out item many people will click.
- **Principle:** Focus stays inside an open menu [WCAG-2.4.3] [desktop:APG-DIALOG].
- **Fix:** Replace pointer-events: none on .menu [aria-disabled=true] with cursor: default, and ignore clicks on it (onClick already returns for aria-disabled). Then a click leaves focus on the greyed-out item, inside the menu.

## What works

- Run again is in the right place: in the first group of the ⋯ menu, between Show last run / Show output and Copy command. That matches the owner's request without adding a button to the card.
- Run again is greyed out rather than hidden on past days, while running and offline, so the menu keeps a stable shape (macOS convention). Arrow keys skip it, and Enter on it from the keyboard starts the run.
- Right-click on the card body opens the same menu as the ⋯ button. When you choose Run again, focus lands on the card's ⋯ button, as specified.
- On the Failed run screen, a successful run clears the error and the blurred overlay.
- The menu fits at 720×480 by opening upward. In dark mode at 200% text, inspect found no contrast, clipping or target issues in the menu or the Running state.

## Not checked

- A re-run that fails again: the prototype always succeeds, so I couldn't see whether the error returns with a new time.
- Real run durations: the prototype uses a fixed 0.9 s timer, so I didn't check runs long enough to need progress or a cancel.
- How VoiceOver announces the Running status and the result; I didn't use a screen reader.
- Opening the menu with ⇧F10 / the Menu key on a focused card and then choosing Run again; I only drove the ⋯ button, right-click and arrow keys.
- A real macOS window, menu (NSMenu) behaviour and the native context menu; this was a browser canvas only.
- Window sizes between 720 and 1440, the 2560×1440 maximum, and the loading and empty states: these were out of scope for this change.
- Run again in a widget waiting for approval: that menu shows Approve / Don't run instead, by design, and I didn't review it.
- Screens other than the three in scope. Port: the brief named 9476, but this shell only allowed 61100, so I used that.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
