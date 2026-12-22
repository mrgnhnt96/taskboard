# Taskboard for iPhone theme

Version 1.1.0 · tokens: design/phone/theme.tokens.json (extends the Mac app's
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
| Depth | flat; a shadow only under the floating tab bar and New | open | the only things above the content |
| Tabs | Needs me, Goals, Ideas (Backlog inside), Releases | open | four places, each with a name |
| New | round button beside the tab bar; above it at the largest text sizes | open | reachable with a thumb on every tab |
| Several Macs | top-right control filters every tab; Mac names show in rows | open | with one Mac it's an icon and the names go away |
| Connection | the same local network first; Tailscale is an extra for other networks | locked | Morgan, Dec 22, 2026. Connecting a Mac never mentions Tailscale |
| Offering Tailscale | once, in the banner, the first time the phone is away from its Macs; after "Not now" or opening it, only One Mac's Connection section | open | offered without nagging |
| Answer that didn't arrive from the lock screen | a new "Answer not sent" alert with the answer, the reason, Try again and Open the question | open | iOS removes an alert once it's answered; the phone never sends it later by itself |
| Away or just lost | "Away" when the phone is on mobile data, or on a different network from the one its Macs were last seen on; otherwise the plain lost-connection words | open | the phone can't tell a sleeping Mac from an absent one, so it only says "away" when it knows |
| A failed action | its own notice says what didn't happen and offers that same action again; the buttons keep their names | open | a general "Try again" once approved a design that was being sent back |
| Unsent text | kept per item until it's sent, also when a sheet is closed | open | nothing typed is lost |
| An answer for 8:00 AM | waits on the Mac, never on the phone; listed under "Going out at 8:00 AM", where it can be changed or sent now | open | a promise you can't see or cancel isn't safe |
| Undo | stays until used or dismissed, or you change tab; several can be undone in turn; shows on pushed pages too, and covers a dropped goal and a cancelled cut | open | no time limit to race |
| Landscape | tabs and New become a rail at the right; with the keyboard up, one Send sits beside the field | open | nothing floats over the list at a short height |
| Focus | goes to the row that takes the place of one that left, or to the new screen's title | open | VoiceOver never starts again from the top |
| Times | 12-hour with AM or PM | locked | owner's rule |
| Macs sheet | still the filter; "Hours, usage and alerts" opens the Macs page, where each Mac has its own page | open | the sheet stays short and everything about one Mac is in one place |
| How a Mac is reached | two rows on One Mac: Same network, then Other networks (Tailscale, or how to add it) | open | the local network is the way in; Tailscale reads as an extra |
| Writing something new | one full page per kind: the words are the page, options sit under them, the microphone is beside the main button; the title changes the kind and keeps the words | open | the words matter most; a wrong kind costs one tap |
| Dictating | the goal thread becomes the live sound of your voice, then settles back into a line; words go in at the cursor of the field used last. An empty goal leads with one filled Speak your goal button | open | the same mark from the first word to the finished goal |
| A plan coming back | the line works while Claude plans, then splits into one segment per task as the plan arrives | open | you see your words turn into tasks |
| Leaving something unsaved | asks once: keep the draft or delete it; a kept draft is marked in the New menu. Changing kind carries every word along and asks add or replace when that kind has a draft. Unsent answers stay with the word Draft | open | nothing typed is lost by accident |
| Releases for one project | releases in progress for every project come first; one project's changes and Cut a release follow in a tinted block led by its pop-up menu | open | the set of projects grows; what is building matters whichever one is open |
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

Defined in design/phone/frame/screen.html; the ones marked * in design/phone/new-work/screen.html.

| Component | Variants | Tokens |
| --- | --- | --- |
| Header (`.bar`, `.field`) | tab, item, sent | `<state>-container`, `type.headline`, `type.title` |
| Goal thread | header, row, link step | `color.<state>`, `pip.*` |
| Tab bar (`.tabs`) and New (`.new`) | badge, side rail in landscape, large text | `size.new`, `radius.pill`, `type.tab` |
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
| Writing page (`.composer`) * | goal, title and details, two columns in landscape | `type.title`, `type.body`, `size.hit` |
| Option row (`.opt`) * | pop-up value, switch | `size.button`, `pip.*` |
| Kind chips * | bug, gap, follow-up, clean-up | `radius.pill`, `size.hit` |
| Plan wave * | tasks that open to their detail, a review stop | `type.body`, `color.goal` |
| Usage meter * | under the limit, used up | `color.working`, `color.failed`, `color.outline` |
| Build output (`.log`) * | last lines, all lines | `type.ref`, `color.surface-sunken` |

## Changelog

- 1.1.0 (2026-12-22): new work, ideas, releases and Macs. No new tokens. Access from other networks moved from the Macs sheet to One Mac.
- 1.0.0 (2026-12-22): first version, from the Mac app's palette and faces.
