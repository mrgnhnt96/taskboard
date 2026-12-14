# Build this design

`spec.json` in this folder is an approved design, written as data: its screens, each
screen's sections in reading order, each section's members with their real words, the
component and theme tokens that draw each one, the states, and how each section behaves at
each size class. Build from it, not from a screenshot. The design itself is linked in its
`design.artifact`; open it beside the spec.

## 1. Carry the anchors

Every screen, section and member in the spec has an `anchor`, such as
`lists.your-lists.new-list`. Put the same anchor on the element that builds it, so the
build can be checked against the spec by name:

| Stack | Where the anchor goes |
| --- | --- |
| Web | `data-uh="lists.your-lists.new-list"` (or `data-testid`, if the tests already use it) |
| Flutter | `Semantics(identifier: 'lists.your-lists.new-list', child: …)` around the whole control |
| SwiftUI | `.accessibilityIdentifier("lists.your-lists.new-list")` |
| Jetpack Compose | `Modifier.testTag("lists.your-lists.new-list")` |

A member's element is the whole thing a person sees as that member: the button itself; for
a field, the wrapper holding its label, input and message. A list's rows all share
`<list anchor>.row`. Anchors never go into visible text, an accessible name, an `id` or a
class.

In Flutter, `identifier` is never shown or read to people, but it gives the widget a
semantics node of its own, so wrap the whole control, not a piece of its label. Around a
sliver, use `SliverSemantics`. A `NavigationRailDestination` or `BottomNavigationBarItem`
isn't a widget the check can see on its own: put the item's anchor on its `icon`. The check
reads order as the screen reader does: if the rail or bottom bar comes before the page in
the widget tree but after it in the spec, give each a `Semantics(container: true, sortKey:
OrdinalSortKey(…))` in spec order. Don't replace a `Key` that is already there.

## 2. Build section by section

1. **Parts first.** Each member names its `component` and `variant`. Map each one to the
   project's own component. When that component comes from a library (shadcn/ui, Material,
   Cupertino), keep its behaviour and accessibility, and re-skin it with the theme's
   tokens: its colours, radius, shadow, type and spacing come from the spec, never the
   library's defaults. Don't rebuild a library component just to change how it looks. A
   member with `"part": "new"` needs a component that doesn't exist yet: build it, with
   its states, before any screen uses it.
2. **Then the shell.** The screens and their routes, the chrome sections (bars, tabs,
   rails) and the panes, with their `layout` at every size class.
3. **Then the content sections, in spec order,** primary pane before secondary. For each
   section: its members in order; `"copy": "fixed"` words exactly as written (into the
   strings file, if the project has one); the named component and variant; the named
   tokens, never a raw colour, size or spacing; the `states` it shows in, and what
   changes in each (`when`); its `layout` per size class.
4. **Check the section (tier 1) before starting the next,** with the one command for the
   stack in [Run tier 1](#run-tier-1), scoped to that section's anchor. Fix every miss,
   then commit. The shell is checked the same way, one chrome section at a time.

## 3. Check in three tiers

Most checking is a fast check of one section against the spec. Screenshots are kept to one
pair per screen, and the full review to one at the end. Don't take a full-screen
screenshot to check each section.

| Tier | When | What |
| --- | --- | --- |
| 1. Spec check | After each section | Each of the section's anchors is there, in spec order, with its fixed copy, its colour and type matching the named tokens, and its layout right, at one preset per size class the spec uses, in each state the section shows in, in light and dark. |
| 2. Screenshot pair | Once per screen, when all its sections pass | One screenshot at each of the two presets in the spec's `shots`, in the default state, beside the design at the same preset. Look for what the numbers miss: alignment, visual weight, icons, spacing that reads wrong. |
| 3. Full review | Once, when the flow is done | One UX review of the running build, every screen of the flow, with the spec and the design as the reference (`ultrahand:review` if the ultrahand plugin is installed). |

Each state needs a way in for the checks: a URL, a fixture or a debug switch the build
exposes outside production (for Flutter, the builder below). The check reports a state it
can't reach as `unreachable`; note each one.

### Run tier 1

The ultrahand plugin checks a web or Flutter build against the spec in one command,
`shared/handoff/diff.mjs` in the plugin's folder (`<ultrahand>` below). The plugin's
mobile, tablet and desktop skills give that folder as `${CLAUDE_PLUGIN_ROOT}`; otherwise it
is the newest version folder under `~/.claude/plugins/cache/*/ultrahand/`.
Run it from the project root after each section, with `--screen` set to that section's
anchor. It exits 0 when the section matches, 1 on a miss (each line names the anchor,
state, preset, scheme, the spec and the build) and 2 when it couldn't check. `extra` and
`unreachable` are warnings.

**Web.** Against the running build, with `{screen}` and `{state}` filled into the URL:

```sh
node <ultrahand>/shared/handoff/diff.mjs --spec design/<flow>/spec.json \
  --url 'http://localhost:5173/{screen}?state={state}' --screen lists.your-lists
```

**Flutter.** No device, emulator or web build: it writes a widget test into
`build/uh_check/`, runs `flutter test` (or the binary in `FLUTTER`, such as an fvm one) and
diffs what it measured:

```sh
node <ultrahand>/shared/handoff/diff.mjs --spec design/<flow>/spec.json \
  --flutter . --screen lists.your-lists
```

`--flutter` takes the app's folder. The app gives the check each screen in each state
through a `uhScreen` function in `test/uh_screens.dart` (`--screens <file>` names another).
Write it before the first section's check, and add each state as its section is built:

```dart
import 'package:flutter/material.dart';
import 'package:pantry/main.dart';

Widget? uhScreen(String screen, String state, ThemeMode themeMode) => switch ((screen, state)) {
      ('lists', 'default') => PantryApp(themeMode: themeMode),
      ('lists', 'empty') => PantryApp(themeMode: themeMode, lists: const []),
      _ => null,
    };
```

`screen` is the spec screen's `id` and `state` a state's `id`. Return the widget that shows
that screen in that state with the given theme mode, built in directly with seeded data or
a fake repository, not reached by taps; it may be `async`. Return `null` for a state the
app can't show; it is reported `unreachable`. The check sets the size, pixel ratio and
light or dark itself, at one preset per size class the spec uses.

**Other stacks.** Until there is a command for the stack, write tier 1 as a UI test: find
each of the section's anchors by its identifier, and assert the points in the tier 1 row.

## When the build can't match

When something has to differ from the spec (a platform control that can't take a token, a
field the API doesn't provide), ask the owner; don't decide it yourself. They either change
the design, which comes back as a new spec, or add the difference to `accepted.json` in
this folder:

```json
[
  { "anchor": "add.item.note", "check": "copy",
    "why": "The API caps notes at 80 characters; the placeholder says so.",
    "approved": "Owner, 2026-11-24" }
]
```

`check` is one of `missing`, `order`, `copy`, `token` or `layout`.

## This design: Needs you

The approved canvas is <https://claude.ai/artifact/WF599T7mzJ64jqGouzEhmS>. Its source is
in `canvas/` (`canvas/src/` holds the styles, the sample data and the behaviour). The
current app code is in `crates/taskboard-app/src/ui/home/` (`view.rs`, `groups.rs`) and
`ui/home.rs`.

**GPUI anchors.** The app has no `data-uh` attribute. Put each anchor in
`.debug_selector(|| "<anchor>".into())`, as the left panel already does
(`ui/sidebar.rs`). Tier 1 has no command for GPUI yet. Write it as a GPUI test that finds
each anchor of the section and asserts its text, order and visibility, as "Other stacks"
says above.

**The Sidebar section is a stand-in.** The canvas draws a simple page list so the page has
its frame. The real left panel was designed and built separately (`design/left-panel/`).
Keep that panel as it is, and leave `needs-you.sidebar` out of the build and the checks.

**The spec doesn't hold the inside of a question card.** Rows are data, so every card is
one `needs-you.queue.agents-waiting.row`. Build the card as a new component to match the
canvas:

- **The card.** A neutral surface with no orange fill and no orange body text. The current
  card gets a thin accent edge on the left. Only a long wait turns the age orange (`old`).
  The header has the fold chevron, the project and goal line above the title, the age, and
  then the actions. A folded card shows one line of the question under its title.
- **Answers.** All of a question's options sit in one table. The number key cap comes
  first, then the label, then the description under the label, at the same indent on every
  card. Long labels wrap; they are never cut off. A one-tap answer ends in a send arrow and
  sends on click or on its number key. Multi-select and two-question cards pick first, then
  Send. Beside Send it says what's missing ("None picked", "1 of 2 answered").
- **Repeated actions.** Later and Open new terminal show only on the current card, or the
  one under the pointer or holding focus. Both are also in the ⋯ menu, with the keys L and
  T. A card with no options keeps Open new terminal as its main button in the footer.
- **Goal groups.** Questions from one goal sit under a goal line (L1 in
  `design/LESSONS.md`): the goal's name, its project and "n waiting", with the cards
  indented under it.
- **⋯ menu (also right-click and Shift+F10).** Open terminal or Open new terminal (T),
  Later (L) with its own submenu, Open task, Talk it over, Dismiss, and the goal's items.
  Rows in Decide, Your to-dos and Stopped use the same menu without the terminal item.
- **Undo.** Answering, Later and Dismiss show a message with Undo (⌘Z). It stays while the
  pointer or focus is on it.

**Layout by window width.** The size classes in the spec are approximate. The exact
switches, by the width of the page beside the left panel:

| Page width | Layout |
| --- | --- |
| Under 1100px | One column. Today becomes a strip at the top, and each row's buttons move under its title. |
| 1100px to 1599px | Questions on the left. Today and the quiet lists sit in a column on the right. Content is at most 1260px wide. |
| 1600px and wider | Three columns: questions; Decide, Your to-dos and Stopped; then Today and the quiet lists. Content is at most 1700px wide. When there are no rows, it falls back to two columns. |

**Keyboard.** ↑ and ↓ move between cards and rows. Number keys 1–9 answer the current
card. ← folds and → unfolds; Enter opens the item in the task panel. Inside a card's
answers, ↑ and ↓ move between options and wrap around.

**States.** Many (8), several (3), one, nothing waiting ("No agents are waiting on you. 6
are working."), loading (three placeholder cards; Today shows dashes) and board down (a
banner with Try again; answers and Later are disabled with "Waits until the board is
back").

**No theme yet.** The project has no token file, so the spec's token fields are null and
tier 1 skips the colour and type checks. Use the colours and type of the app's existing
`theme` module that match the canvas. Contrast is at least 4.5:1 for text in light and
dark.

**Accepted in the design.** Icons and hit areas stay the same size at 200% text, while the
key caps grow with the text. Folded cards cut their one-line question with an ellipsis.
