# Taskboard for iPhone theme

Version 1.9.0 · tokens: design/phone/theme.tokens.json (extends the Mac app's
crates/taskboard-app/src/theme.rs)

## Personality

Clear, warm, exact. Cool neutral surfaces with a header that takes the colour of the thing
you're looking at; a plain, highly legible humanist sans with one strong size step; round
controls; almost no shadow; quick, springy motion that shows where something went.

## Decisions

| Decision | Value | Status | Why |
| --- | --- | --- | --- |
| Accent | blue, as on the Mac (`color.primary`) | locked | same product; used for the one main action and the New button |
| State colours | working blue, needs orange, done green, failed red, review purple | locked | the Mac app's meanings; always with an icon and a word |
| Header | tinted with the item's state (`<state>-container`), plain when nothing is waiting | open | tells you what kind of thing it is before you read |
| Goal thread | one segment per task along the bottom of the header; the current one is taller | open | Taskboard's own mark, reused in Goals rows, the link step and the tab icon |
| Type | Atkinson Hyperlegible Next; JetBrains Mono for output only | locked | the Mac app's faces |
| Body size | 17 pt, scales with Dynamic Type | locked | iOS reading size |
| Corners | 16 controls, 24 sheets, pill for buttons and tabs | open | soft enough for a phone, still one family |
| Depth | flat; a shadow only under the floating tab bar, Search and New | open | the only things above the content |
| Tabs | Needs me, Goals, Ideas (Backlog inside) | open | three places, each with a name; Releases gave up its tab |
| Search | a round quiet button at the bottom right of every page: between the tab bar and New where the tab bar shows, at the end of the action bar on a page that has one (above the bar at the largest text sizes), on its own on a page with neither. Not on forms, sheets, connecting a Mac or the lock screen | open | one tap, always within the thumb's reach and away from Stop |
| New | round button at the end of the dock; above the tabs, with Search, at the largest text sizes | open | reachable with a thumb on every tab |
| Way back from Search | Search opens over the page, empty with recent searches; Back returns to that page, its scroll and the button that opened it. A search opened from a result stacks on the first | open | looking something up never loses your place |
| What Search covers | goals, tasks, backlog and ideas, one group each; the group you came from first. Show more adds 24 at a time, up to 100. A Mac that can't be reached is searched in what the phone last saved, and one short line with one action says so | open | the kinds the Macs can search |
| Kinds in Search | a line of chips under the field that scrolls sideways: All, Goals, Tasks, Backlog, Ideas; one at a time, All at first. One kind drops its heading and shows 24 at once. On its side with the keyboard up, the line shows only while a kind is on | open | Morgan, Dec 23, 2026: one kind is often what's meant |
| Search's own Mac | the Macs filter in Search starts as the app's and changes only that search | open | the page underneath stays as it was |
| Search and releases | releases can't be searched yet. When nothing matches a version number, or Search was opened from a release, one row under the message reads Look in Releases | open | a dead end gets a way on |
| Where Releases lives | the right end of the Goals filter line, which says when one is building or failed. A release alert opens that release; Back goes to Releases, then Goals | open | rarely needed, still two taps away |
| Several Macs | top-right control filters every tab; Mac names show in rows | open | with one Mac it's an icon and the names go away |
| Connection | the same local network first; Tailscale is an extra for other networks | locked | Morgan, Dec 22, 2026. Connecting a Mac never mentions Tailscale |
| Offering Tailscale | once, in the banner, the first time the phone is away from its Macs; after "Not now" or opening it, only One Mac's Connection section | open | offered without nagging |
| Answer that didn't arrive from the lock screen | a new "Answer not sent" alert with the answer, the reason, Try again and Open the question | open | iOS removes an alert once it's answered; the phone never sends it later by itself |
| Away or just lost | "Away" when the phone is on mobile data, or on a different network from the one its Macs were last seen on; otherwise the plain lost-connection words | open | the phone can't tell a sleeping Mac from an absent one, so it only says "away" when it knows |
| A failed action | its own notice says what didn't happen and offers that same action again; the buttons keep their names | open | a general "Try again" once approved a design that was being sent back |
| Unsent text | kept per item until it's sent, also when a sheet is closed | open | nothing typed is lost |
| An answer for 8:00 AM | waits on the Mac, never on the phone; listed under "Going out at 8:00 AM", where it can be changed or sent now | open | a promise you can't see or cancel isn't safe |
| Undo | stays until used or dismissed, or you change tab; several can be undone in turn; shows on pushed pages too, and covers a dropped goal and a cancelled cut | open | no time limit to race |
| Landscape | tabs, Search and New become a rail at the right; a page without tabs keeps Search in the rail's place, in a column of its own; with the keyboard up, one Send sits beside the field | open | nothing floats over the list at a short height |
| Focus | goes to the row that takes the place of one that left, or to the new screen's title | open | VoiceOver never starts again from the top |
| Landscape, on an item's page | the buttons sit beside the title and scroll with it; portrait and 200% text keep them at the bottom | open | a bar at a short height hid the content |
| Goal page | three fixed tabs: Tasks, About, Attachments; waves are headings that fold, finished ones start folded; past 12 tasks a row to find one and to filter them, with counts in the menu; past four waves "Wave 8 of 12" moves into the top bar once the list has scrolled and opens a list to jump by | open | works the same for 3 tasks and 100 |
| Stopping work | top right, away from the thumb, and asks first, for a goal and for one task; a stopped task offers Resume, then Start again | open | hard to do by accident |
| Paused with a problem | paused is a second fact beside the problem ("Failed · Paused"); starting one task never clears a pause or a review stop | open | a pause must not hide what is wrong |
| Goals list | Stuck, Running, Ready to start, Finished; a goal with one task started by hand sits in Running as "1 task working" | open | what needs a person comes first |
| Usage limit | one line at the top of Goals says when work starts again; its tasks say "Held" | open | the list would look idle for no reason |
| Backlog items | "Drop", never "Close", with Undo | open | Close also shuts sheets |
| 200% text | top bar and buttons stay on screen with their words held to 22 px; at a short height only the main action stays | open | Back and the main action are always in reach |
| A start time | set, changed and removed in one sheet; the time shows as the item's state | open | anything set for later can be found and undone |
| Can't reach the Mac | actions go off, but the way to a question or design stays on, drawn as a second button | open | reading still works |
| Times | 12-hour with AM or PM | locked | owner's rule |
| Macs sheet | a row filters; the three dots at its end swap the sheet for that Mac's own: connection, name and picture, disconnect, with Back to the list. With one Mac the whole row does it. There is no Macs page and no page for one Mac | open | a Mac is opened from its own row, without leaving the tab |
| Hours, usage and alerts | one page with those three for every Mac, whatever the filter; a Mac's alerts open in a sheet, or are switches on the page with one Mac. Opened from the Macs sheet | open | the button opens what it says |
| How a Mac is reached | two rows on One Mac: Same network, then Other networks (Tailscale, or how to add it) | open | the local network is the way in; Tailscale reads as an extra |
| Writing something new | one full page per kind: the words are the page, options sit under them, the microphone is beside the main button; the title changes the kind and keeps the words | open | the words matter most; a wrong kind costs one tap |
| Dictating | the goal thread becomes the live sound of your voice, then settles back into a line; words go in at the cursor of the field used last. An empty prompt leads with one filled Speak your prompt button | open | the same mark from the first word to the finished plan |
| A plan coming back | the line works while Claude plans, then splits into one segment per task as the plan arrives | open | you see your words turn into tasks |
| Leaving something unsaved | asks once: keep the draft or delete it. One draft is kept for each kind and project; the New menu marks the kinds that have one in the project it starts in, and lists the drafts of other projects. Changing kind carries every word along and asks add or replace when that kind has a draft. Unsent answers stay with the word Draft | open | nothing typed is lost by accident |
| The project of new work | the one Goals is filtered to, or else the one used last whose Mac answers. It leads the page, on a line of its own under the bar; in a low screen it's in the bar | open | the project is right from the start, and plain to see while writing |
| A project that can't take the work | stays on the line with its reason, and is never swapped for another. In the chooser it's off, with the same reason | open | work never lands somewhere nobody chose |
| Choosing a project | in the page's place, not in a sheet: the three used last, the others, and a field to find one past eight projects. The words, the cursor and the keyboard stay; Return takes the marked match. The Goals and Backlog filters use the same list | open | two taps, without losing your place |
| Writing fields | one card with a thin line between its fields; the field in use has a ring. In a low screen they're side by side | open | ruled lines read as a list, not as somewhere to write |
| Writing at 200% text | the bar and the buttons hold their words to 22 px. In a low screen the buttons come after the words, and with the keyboard up the main one is right above them | open | nothing covers what's written |
| A sent prompt | is under New on Goals as Planning at once, then with the name and state of the goal or task it became, and opens its plan | open | what was sent can be found again |
| Releases for one project | releases in progress for every project come first; one project's changes and Cut a release follow in a tinted block led by its pop-up menu | open | the set of projects grows; what is building matters whichever one is open |
| Prompt | first in the New menu, in Goal's place: say what you want done, and Claude plans it as one task or a goal. Claude picks unless you do. A new task can be planned first too, except where there's no checkout | open | nobody has to size the work before it's written |
| Planning it the other way | in More on the plan's page. Undo and Stop go back to the first plan; once both are there, More switches between them, until one of them starts | open | a wrong guess costs one tap, and nothing planned is lost |
| Changing a planned task | in place, on the writing page, with Save and Start now; Cancel goes back to the plan and asks only when something changed | open | a small fix doesn't need a new plan |
| Plan under way | carries on when you leave; its idea says where the plan is | open | writing a goal never means waiting on the screen |
| Usage limit | shown before you run, with Run at the reset time as the filled button | open | the choice comes before the failure |

## Banned

- Labels or helper lines that show no data
- State shown by colour alone
- A second filled blue button in the same section
- Boxed cards around every row; rows are separated by space
- Segmented controls for sets that grow (use a pop-up menu)
- Spinners over content already on screen

## Motion

Reduce Motion replaces every move with the 160 ms fade. Nothing loops except the working
segment.

| Moment | What moves | Token |
| --- | --- | --- |
| Press | button scales to 94% | `motion.press` 80 ms |
| Open an item | push from the right | system push |
| New menu | grows out of the button, + turns to × | `motion.move` 240 ms, `motion.spring` |
| Sheet | rises from the bottom | `motion.move` 240 ms |
| Answer sent | header recolours from needs to working, the segment settles, the next item comes up | `motion.recolour` 320 ms |
| Not sent | the message drops in above the buttons, the answer stays | `motion.fade` 160 ms |
| Dictating | bars follow the voice, then settle into the line | `motion.press`, `motion.move` |
| Plan arrives | the line splits into the tasks' segments, the header recolours | `motion.recolour` 320 ms |

## Haptics

| Name | When | UIKit |
| --- | --- | --- |
| choose | picking an answer, changing tab or Mac | `UISelectionFeedbackGenerator` |
| press | New, opening a sheet, putting off | `UIImpactFeedbackGenerator(.light)` |
| sent | an answer or action reached the Mac | `UINotificationFeedbackGenerator(.success)` |
| refused | nothing picked, not sent, Face ID refused | `UINotificationFeedbackGenerator(.error)` |

## Components

Defined in design/phone/frame/screen.html; the ones marked * in design/phone/new-work/screen.html, and the ones marked ★ in
design/phone/goals (`parts.css` and `app.js`); the ones marked ◆ in design/phone/search (`parts.css` and `app.js`);
the ones marked ▲ in design/phone/goal-filter (`parts.css` and `filter.js`); the ones marked ■ in design/phone/new-project
(`parts.css` and `create.js`; prompts and planned tasks are in `attach.js` and `attach.css`).

| Component | Variants | Tokens |
| --- | --- | --- |
| Header (`.bar`, `.field`) | tab, item, sent | `<state>-container`, `type.headline`, `type.title` |
| Goal thread | header, row, link step | `color.<state>`, `pip.*` |
| Tab bar (`.tabs`), Search (`.find`, alone in `.finddock`) ◆ and New (`.new`) | badge, side rail in landscape, large text; Search at the end of an action bar | `size.new`, `radius.pill`, `type.tab` |
| Macs control (`.barbtn.pill`) | several Macs, one Mac | `size.hit`, `type.meta` |
| Row (`.row`) | item, goal (state word first, in the state's colour), count, swipe for Later | `size.row`, `type.body-strong`, `type.meta` |
| Answer (`.option`) | plain, with detail, chosen, off | `option.*`, `radius.control` |
| Button | main, second, Face ID, off | `button.*`, `size.button` |
| Notice (`.notice`) | lost connection, away (`.offer`, two links once), Local Network off (Open Settings), failed action with its named retry, nothing picked; inset on the header's tint as `.banner` | `type.meta`, `color.surface-sunken` |
| Sheet and choices | list, form, Face ID | `sheet.*`, `radius.sheet` |
| Quiet rows (`.disc`, `.putrow`) | Going out at 8:00 AM, Put off, Closed today, Handled for you; each only when it holds something | `type.body`, `type.meta` |
| Undo bar | Undo, Dismiss | `color.on-surface`, `radius.media` |
| iOS permission alert (`.sysalert`) | Local Network | `type.notice` (drawn by iOS; the second line is the app's own reason) |
| Lock-screen alert | with answers, answer not sent, plain | `type.notice` (system font, drawn by iOS) |
| Writing page (`.composer`) *, revised in ■ | prompt, title and details on one card (`.fields`), a planned task being changed, two columns in landscape | `type.title`, `type.body`, `size.hit`, `radius.control`, `color.outline` |
| Project line (`.projline`) ■ | chosen, with the reason it can't be used, in the bar in landscape | `size.hit`, `type.strong`, `type.meta`, `color.failed` |
| Project chooser (`.choosing`) ■ | recent and other projects, finding with the match underlined, none found, one that's off with its reason; also the filter of Goals and Backlog | `size.hit`, `type.body`, `type.meta`, `color.surface-sunken` |
| Attachments ■ | tiles under the words, a picture or a file with its name and size; open, remove, Undo; too big; the camera is off | `radius.control`, `size.hit`, `type.meta` |
| Attach button ■ | beside the microphone, with a count once something is attached | `size.button`, `color.primary` |
| Sending line ■ | in the place of the buttons: which one is going, and Stop | `type.strong`, `color.working` |
| Option row (`.opt`) * | pop-up value, switch | `size.button`, `pip.*` |
| Kind chips * | bug, gap, follow-up, clean-up; in Search: All, Goals, Tasks, Backlog, Ideas | `radius.pill`, `size.hit` |
| Plan wave * | tasks that open to their detail, a review stop | `type.body`, `color.goal` |
| Planned task ■ | details, done when, estimate, your words; ready, running | `type.body`, `color.needs`, `color.working` |
| Usage meter * | under the limit, used up | `color.working`, `color.failed`, `color.outline` |
| Build output (`.log`) * | last lines, all lines | `type.ref`, `color.surface-sunken` |
| Section tabs (`.sects`) ★ | chosen, plain; fixed sets only, never waves | `radius.pill`, `color.surface-sunken` |
| Wave heading (`.wave`) ★ | open, folded, done with a tick | `type.body-strong`, `type.meta` |
| Progress row (`.progress`) ★ | goal thread with "3 of 11" at its end | `pip.*`, `type.meta` |
| Goal link (`.goallink`) ★ | on a task and a backlog item | `type.meta`, `size.hit` |
| Time wheel (`.wheel`) ★ | day, hour, minute, AM or PM | drawn by iOS (`UIDatePicker`) |
| Pull request ★ | checks, reviews, conflicts, merged, link to GitHub | `color.<state>`, `type.body` |
| History (`.events`) ★ | newest three, then "Show older" | `type.body`, `type.meta` |
| Search field (`.searchbar`) ★, revised in ◆ | empty with recent searches (they stay until the second letter), results by kind, no match, a Mac that can't be reached; the placeholder is `color.on-surface-variant` | `size.hit`, `color.surface-sunken` |
| Find and filter row (`.findrow`) ▲ | All tasks, a group on in its state colour with its count (`.pill.chosen`), field alone, kept under the top bar; at large text it stacks and scrolls away, and the bar carries the filter | `size.hit`, `<state>-container`, `color.surface-sunken` |
| Filter menu (`.tallies`) ▲ | a radio row per group with its count, the one that's on has a tick | `type.body`, `type.meta` |
| More to answer (`.kind .more`) ▲ | "Needs you · 2" in the goal's status while a filter hides it; opens Needs me | `size.hit`, `type.meta` |
| Fold line (`.fold`) ▲ | "39 done", "28 more waiting" | `size.hit`, `type.body` |
| Row leaving (`.leaving`, `.entering`) ▲ | closes up two seconds after the change; fades with Reduce Motion | `motion.*` |

## Changelog

- 1.9.0 (2026-12-24): each Mac opens from its row in the Macs sheet; hours, usage and alerts have a page of their own. Where this differs from the new-work and mac-names designs, design/phone/mac-access wins. No new token values.
- 1.8.0 (2026-12-24): pictures and files go with new work. The pickers, the camera and the paste menu are drawn by iOS. No new token values.
- 1.7.0 (2026-12-24): Prompt takes Goal's place; Claude plans it as one task or a goal. Where this differs from the new-work design, design/phone/new-project wins. No new token values.
- 1.6.0 (2026-12-24): new work starts in a project and changes it in place; its fields are one card. Where this differs from the new-work design, design/phone/new-project wins. No new token values.
- 1.5.0 (2026-12-23): Search can show one kind, from a line of chips. No new token values.
- 1.4.0 (2026-12-23): goals past 12 tasks can be filtered and searched by name. Where this differs from the goals design, design/phone/goal-filter wins. No new token values.
- 1.3.0 (2026-12-22): Search on every page, at the bottom right; Releases moved from the tabs to the Goals page. Where this differs from the frame, goals or new-work designs, design/phone/search wins. No new token values.
- 1.2.0 (2026-12-22): goal, task, search and backlog parts added. No new token values.
- 1.1.0 (2026-12-22): new work, ideas, releases and Macs. No new tokens. Access from other networks moved from the Macs sheet to One Mac.
- 1.0.0 (2026-12-22): first version, from the Mac app's palette and faces.
