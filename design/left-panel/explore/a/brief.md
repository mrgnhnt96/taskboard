# Concept brief

## Requirements

**App.** Taskboard, a native macOS app (GPUI, not a web app) that shows a local task board:
AI coding agents work tasks in terminals, tasks belong to goals, and the owner (Morgan)
watches the work and answers when an agent needs them. The app is mostly read-only. It has a
macOS menu bar that already lists every page with its shortcut (⌘1–⌘7), Search (⌘K) and
Settings (⌘,).

**The screen being redesigned.** The window is a left panel (248 px wide today) beside the
page. A task opens in a panel on the right of the page; a goal opens its own page. In scope
is the left panel and, where it helps, how the whole window is laid out. Morgan's notes on
the panel today, in their words:

1. "I am starting to dislike the layout of this left panel. Do all of these need to live
   here? Can we reorganize the screen somehow?" (pointing at the list of pages)
2. "I don't like we have so little area to see what we are working on right now. This is
   the main priority, so we need to make it that way." (pointing at Active goals: about
   three and a half goals fit between the seven page rows and the block at the bottom)
3. "Change this to an icon" (the Settings text button at the bottom right). Decided.

Decide for each thing in the panel whether it stays, moves or folds away, and where it goes.
Current work must be the main thing.

**What the panel holds today, top to bottom (real content):**

- The window's title bar strip (44 px; the traffic lights sit on it; it drags the window).
- Search field: "Search tasks, goals, T14…" with ⌘K. Opens a search overlay.
- Seven pages, one row each with a coloured mark and a count:
  Needs you **8** (orange, loud: the owner's queue, the home page) · Projects 17 ·
  Goals 6 with "3 stopped" in orange beside it · Backlog 315 (untriaged issues) · Ideas ·
  Days 5 (orange: unseen recaps) · Releases (only shown when a project has releases).
- ACTIVE GOALS: every goal in progress, those stopped for the owner first. Each row:
  ref (G341, purple, mono) · name (truncated) · a stop glyph at the end when stopped
  (`?` needs your answer, `‖` held, `×` failed) · a status bar split into done (green),
  in review (teal), needs you (orange) and not started (grey) · a line "5 of 7 · ? Needs
  your answer" (orange when stopped) · last update "8m ago" (orange and bold when the goal
  looks stuck: no update for 30 min while running). Click opens the goal's page; the open
  goal is highlighted.
- Footer, three rows:
  - Health line: a dot and "Midna running" when all is well, else the worst problem
    ("The board is slow · +2 more", red/orange). Click opens a popover listing each problem
    with its buttons (Try again, Copy details…). Beside it a "Streams" pill whose hover card
    lists the event sources.
  - Usage block: three meters, "5h 23%", "7d 87%" (orange), "Today 0% left" (red, bold),
    and "As of 11:31 AM". Click opens Settings › Usage.
  - Work hours "8a–2:30p" with a green dot (orange when outside hours; click opens Settings ›
    Hours) and a "Settings" text button (⌘,), which becomes an icon.

**Real active goals** (use these; a goal name can be 80 characters):

| Ref | Name | Progress | State |
| --- | --- | --- | --- |
| G349 | Put The Alleyway logo everywhere we brand | 0 of 11 | ? Needs your answer · 4m ago |
| G341 | Taskboard app fixes | 2 of 7 | ? Needs your answer · 8m ago |
| G344 | Booth iPads install new app releases on their own through MDM | 8 of 9 | × Failed · 22m ago |
| G345 | Clear sip's open backlog | 3 of 7 | ‖ Held · 1h ago |
| G338 | Get thealleyway.info measured, indexed and listed, with Addison doing the repeat work | 19 of 20 | 1 in review · 3m ago |
| G336 | Put the new landing page on thealleyway.info | 3 of 5 | running · 1m ago |
| G17 | Reminders and daily summary | 9 of 11 | 1 in review · 12m ago |
| G225 | Gmail unsubscribe button for cold email | 2 of 3 | running · 48m ago (stuck) |
| G15 | Family calendar | 0 of 3 | running · 6m ago |
| G20 | iPhone and iPad app | 0 of 2 | Starts after G15 |
| G222 | The desktop app | 99 of 100 | running · 2m ago |
| G101 | Tasks page filters on fewer lines | 1 of 2 | running · 15m ago |
| G193 | Picto: take payments through Stripe instead of Lemon Squeezy | 11 of 12 | 1 in review · 30m ago |
| G81 | Apple Card spending from the iPhone | 6 of 7 | running · 9m ago |

Use the first 6 for the default state and all 14 for a "Many goals" state. Also design an
"All clear" state (no active goals) and a "Problem" state (the health line reads "The board
is slow · +2 more").

**Owner's standing rules (from earlier corrections):**

- Times are 12-hour with AM/PM ("11:31 AM"), never 24-hour.
- No filler: no helper or instruction text, and no labels that show no data.
- One home per object: a goal opens inline lists or its own page; a task opens in the right
  panel. No goal peek panels.
- Long lists render only what's visible (virtualized); don't design anything that needs all
  rows drawn.
- Don't switch between members of a set that grows (waves, channels) with tabs; use a
  pop-up menu. A fixed set (the pages) is fine.
- No new actions that change the board: the panel only navigates and shows status.

**Window.** Native macOS: min window 900 × 560, open at MacBook 13″ 1440 × 900. It must hold
at the short 1366 × 600 window and with all 14 goals. Pointer and keyboard; shortcuts as
above. Light and dark.

**Theme.** Use only the custom properties in `design/left-panel/theme.css` (Taskboard's own
colours from its code); include that file's contents in your screen's `<style>` and put
the class `tb` on your window root. Type sizes 11 / 12 / 13 / 14 px in rem; spacing on the
4/8 px scale; a 2 px focus ring in `--focus-ring`. Status colours only for status.

**What to build.** One concept, as `screen.html` following the screen contract in
`/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/shared/canvas/README.md`
(read its "Screen contract" section; respond to size with `@container screen`, rem for text,
px for targets and gutters, `light-dark()` colours, `data-nav` / `data-show-state`).
Read `/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/skills/desktop/references/principles.md`
first. Build the key screen and one transition:

1. **Needs you** (the home page) with the panel: the page itself can be light (its title
   "Needs you", and three or four rows such as "G341 · T4165 asks: Which layout for the left
   panel?" and "G344 · T4120 failed: MDM profile rejected"), since the panel and the window's
   layout are the subject.
2. **Goal page**, reached by clicking G341 in the panel: the page shows the goal's title
   "Taskboard app fixes", its progress line "2 of 7 · ? Needs your answer", and a few task
   rows; the panel marks G341 as open.

Any popover or menu your position introduces opens in place on these screens. The states are
`default`, `many`, `clear` and `problem` (use `data-show-state`). Make it work like a Mac app:
hover, visible focus, Tab and arrow keys, tooltips with shortcut keys. Size it for the
`macbook` preset first, then check the 900 × 560 minimum and the 1366 × 600 short window.

Write only inside your own folder. When done, reply with your position in one line and
three lines on how many goals fit at 1440 × 900 and at 1366 × 600, and what moved where.

## Your position

**Work only, pages on top.** The left panel holds only current work: search, then Needs you as its first row, then every active goal filling the rest of the height in two-line rows. The other pages (Projects, Goals, Backlog, Ideas, Days, Releases) move to a bar across the top of the page column, with their counts; as the window narrows the least-used pages fall into a More menu. The board's health, the usage reading and work hours move to the right end of that top bar as compact readouts that open popovers, and Settings is a gear icon there.

Your folder: `design/left-panel/explore/a/`. Write `screen.html` there.
