## Verdict

This is a macOS native GPUI app, reviewed as a desktop pointer-and-keyboard window. I drove the ultrahand canvas build with real mouse and keyboard input at laptop-hd 1366×768, 900×560 (the minimum), 1366×600 (short) and 2560×1440 (the maximum). I covered the Default, Many, All clear and Problem states, both screens, light and dark, and 200% text, and measured with inspect at each. The scope was this round's diff only.

**First impression.** The new filter row is quiet. It reads as part of the Active goals section: "All projects" with a funnel icon at rest, and a white chip with a bold name and an × when a filter is on. The panel still reads as organised. The project name now starts each row's second line, so the owner can see a goal's project without opening it, which answers the request. The keyboard model is mostly right:
- Down, Space or Enter open the menu, with focus on the checked item.
- Arrows, Home and End move inside it, and Enter picks.
- Esc and Tab close it and return focus to the button.
- The × clears the filter.

Dark mode has no contrast failures.

**Counts:** 0 Catastrophe, 1 Major, 6 Minor, 3 Cosmetic. All of them are caused by this round, except that R6 is partly already there.

**Top problem:** the filter is remembered between launches and silently hides goals from other projects that are waiting on the owner. After a relaunch with "purah" set, G341 and G345 (both waiting on you) are gone from the panel. The only cue is the small "purah" chip, and the "Needs you 8" badge above now disagrees with the list.

## Findings

### R1 · 3 Major · A remembered filter silently hides goals that are waiting on the owner
- **Element:** Needs you and Goal › Panel › Active goals › Waiting on you group, with a project filter on (seen with purah and addison), Default and Many states, every size; also after a relaunch (page reload). Caused by this round.
- **Evidence:** Confirmed
- **Problem:** With the filter on, 'Waiting on you' shows only that project's stopped goals. With addison set the whole group disappears. The filter is remembered, so on the next launch the owner sees a short, calm list and may not notice that G341 (asks you) and G345 (held) are hidden. The 'Needs you 8' badge still counts every project, so the badge and the list disagree. The only cue is a 12 px chip that reads 'purah'.
- **Principle:** Visibility of system status [NNG-H1]; one fact, one place [SEC-7]; error prevention [NNG-H5]
- **Fix:** Leave the 'Waiting on you' group unfiltered: a goal stopped on the owner always shows, whatever the filter. Filter only 'In progress'. If the owner wants the whole list filtered, at least add a muted line at the end of the waiting group: '2 more waiting in other projects ›', which clears the filter when clicked. Also put the count in the chip ('purah · 4 of 6'). Either restore the filter only within the same session, or show the chip in --accent text on launch, so a remembered filter is obvious.

### R2 · 2 Minor · The open goal disappears from the panel when the filter excludes it
- **Element:** Goal › Panel › Active goals, G341 open (aria-current), filter set to purah, 1366×768. Caused by this round.
- **Evidence:** Confirmed
- **Problem:** With G341 open, choosing purah removes G341 from the list. The page still shows G341, but the panel no longer marks where the owner is, and arrow keys in the list can't get back to it.
- **Principle:** Selection is kept and shown in each pane [tablet:AND-CANON]; visibility of system status [NNG-H1]
- **Fix:** Keep the open goal in the list while a filter excludes it. Pin it at the top of its group at 60% opacity with its project shown ('taskboard · ? Asks you'), and drop it as soon as another goal is opened.

### R3 · 2 Minor · Right-click 'Show only' offers only a multi-project goal's first project
- **Element:** Needs you › Panel › goal row context menu on G338 (addison + purah), G17 (da_hunts + zonai) and G225 (outreach + homelab). Caused by this round.
- **Evidence:** Confirmed
- **Problem:** The row shows 'addison + purah', but the menu offers only 'Show only addison', because data-proj is proj[0]. To see purah's goals from this row the owner has to switch to the filter menu. The command also reads as if the goal belongs to addison alone.
- **Principle:** Match between the system and the real world [NNG-H2]; consistency [NNG-H4]
- **Fix:** Add one item per project: 'Show only addison' and 'Show only purah'. Group them under a separator, or use a 'Show only' submenu when a goal has three or more projects.

### R4 · 2 Minor · Arrow keys stop at the disabled 'Show only' item, so Copy ref can't be reached by keyboard
- **Element:** Needs you › Panel › goal row context menu while the row's project is already the filter (G338 with addison set), 1366×768. Caused by this round.
- **Evidence:** Confirmed
- **Problem:** With 'Show only addison' disabled, pressing Down from 'Open its next task' three times keeps focus there. Focus never passes the disabled item, so 'Copy ref' can't be reached in the menu. ⌘C on the row is the only workaround. The disabled item also gives no reason it is disabled.
- **Principle:** Keyboard [WCAG-2.1.1]; arrows move within menus [MS-KBD]
- **Fix:** Make the menu's roving focus skip disabled items (filter out button:disabled), as macOS menus do. Better still, replace the disabled item with an enabled 'Show all projects' when that project is already the filter.

### R5 · 2 Minor · The status word is cut before the project name
- **Element:** Needs you › Panel › Active goals › G338 second line ('addison + purah · 1 in rev…'), 900×560 and Problem state; the same risk applies to G17 and G225 in Many. Caused by this round.
- **Evidence:** Confirmed
- **Problem:** In the diff the status (.what) has flex-shrink 1000, while the project can take up to 55% of the line. So in a narrow panel the status, which says whether the goal needs anything, is cut first ('1 in rev…'), and the project name, which is secondary, stays whole. inspect measures 3–5 px of '1 in review' hidden.
- **Principle:** Hierarchy: the primary information wins space [SCR-2]; visibility of system status [NNG-H1]
- **Fix:** Reverse the priorities. Make .what flex: none, and give .proj flex: 0 1 auto with min-width: 3ch and no max-width, so the project truncates ('addison + pu…') before the status. For two or more projects, show 'addison +1' with the full list in the tooltip.

### R6 · 2 Minor · Muted text on a hovered row falls below 4.5:1
- **Element:** Goal › Panel › Active goals › hovered row (G345): .frac '3/7', .ago '1h ago' and the '·' separator, light, 2560×1440. The 3/7 count is caused by this round; the timestamp was already there.
- **Evidence:** Confirmed
- **Problem:** On the hover fill #e1e5e9, the --muted #5f6b7a text measures 4.28:1. The new 11 px 'done/total' count is the hardest to read, and it is read while the pointer is on the row.
- **Principle:** Contrast (minimum) [WCAG-1.4.3]
- **Fix:** On .goal:hover, set .frac, .ago and the separator to --text-2. Or lighten the hover fill to #e8ebef, which gives about 4.6:1 for #5f6b7a.

### R7 · 2 Minor · Filter menu rows overlap at 200% text
- **Element:** Needs you › Panel › project filter menu, Many state, 1366×600, text 200%. The fixed row height comes from the shared .ctx style, which the goal context menu also uses (already there).
- **Evidence:** Confirmed
- **Problem:** Menu buttons stay 28 px tall while the text grows to 26 px. inspect reports every adjacent label overlapping (da_hunts/purah, purah/taskboard and so on). The list reads as a dense block, and a click can land on a neighbouring project.
- **Principle:** Resize text [WCAG-1.4.4]
- **Fix:** Replace height: 28px on .ctx button with min-height: 1.75rem and padding-block: 0.25rem, so rows grow with the text. Size the check and the filter icon in em (0.875em).

### R8 · 1 Cosmetic · A filtered multi-project goal loses its other projects
- **Element:** Needs you › Panel › Active goals › G17 (da_hunts + zonai) with da_hunts set, Many state. Caused by this round.
- **Evidence:** Confirmed
- **Problem:** While a filter is on, the project text is hidden from every row, so G17 no longer shows that it also belongs to zonai.
- **Principle:** Recognition rather than recall [NNG-H6]
- **Fix:** While filtered, show only the other projects: '+ zonai · 1 in review'. Hide the project text only for goals that have just the filtered project.

### R9 · 1 Cosmetic · The filter shows even when there is only one project
- **Element:** Panel › Active goals › filter bar (code: shown whenever any goal is active). Caused by this round.
- **Evidence:** Confirmed
- **Problem:** When every active goal shares one project, the menu offers 'All projects' and that one project. The control does nothing useful and takes a row away from the list. The owner has already asked for this rule (LESSONS L3).
- **Principle:** Owner lesson L3; every element earns its place [SCR-5] [NNG-H8]
- **Fix:** Render the filter bar only when projectsOf(all).length > 1, or when a filter is already on, so it can still be cleared.

### R10 · 1 Cosmetic · Same stop reason, two names; and no type-ahead in the menu
- **Element:** Goal › Panel row '? Asks you' versus the Goal page header and the row's accessible name, '? Needs your answer'; Panel › project filter menu, typing a letter. Caused by this round.
- **Evidence:** Confirmed
- **Problem:** Shortening the status word left the panel saying 'Asks you' while the page beside it and the accessible name say 'Needs your answer'. Separately, in the filter menu, typing 't' doesn't jump to taskboard as a macOS menu would. With 11 projects that means arrowing through them.
- **Principle:** Consistency [NNG-H4]; flexibility and efficiency [NNG-H7]
- **Fix:** Use 'Asks you' in the row's accessible name and in the Goal page header too (or 'Needs you' in both). Add type-ahead to the menu: a printable key moves focus to the next item whose label starts with that letter.

## What works

- The filter is a pop-up menu, not tabs, as LESSONS L2 and L3 ask. It sits as one quiet row inside Active goals. The on state is a white chip with a bold name, an accent funnel and an ×, which reads clearly in light and dark.
- The menu sorts projects by goal count, shows each count, marks the current choice with a check and aria-checked, and puts focus on that choice when it opens. Down, Space and Enter open it; arrows, Home and End move; Esc and Tab close it and return focus to the button.
- The project at the start of line 2 answers the request without making the row taller. A multi-project goal reads 'addison + purah', and the accessible name includes the projects.
- Dark mode passes contrast everywhere I measured. The filter button and × are 28 px targets, and the panel now grows with text size (525 px at 200%).

## Not checked

- VoiceOver output for menuitemradio, aria-expanded and the 'Showing X's goals' toast. Whether GPUI exposes these roles.
- Native GPUI rendering: real menu chrome (an NSMenu would bring its own type-ahead and keyboard handling), text metrics and title-bar vibrancy.
- Persistence across a real app relaunch. I tested a page reload with localStorage only.
- The composition audit script (audit.mjs). I judged composition from the screenshots at 900×560, 1366×768 and 2560×1440.
- The macbook, macbook-15, desktop-fhd, desktop-qhd and snap-half presets were not inspected one by one. The panel layout is the same at each width I measured.
- The loading state: data loading is not modelled in the prototype.
- Seen in passing, out of scope: the search field edge still fails non-text contrast (field-edge 1:1, light and dark). The keyboard focus tooltip 'Show one project's goals' appears when focus returns to the filter button and covers the group header below it.
- One reviewer finds only some of the problems; a second reviewer or a usability test will find more [NNG-HE].
