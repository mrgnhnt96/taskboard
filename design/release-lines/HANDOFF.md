# Release lines: notes for this build

Read these first, then the generic brief below.

- **Stack.** The Mac app is GPUI, so there is no tier 1 command. Put each anchor on its
  element with `.debug_selector(|| "<anchor>".into())`, as `ui/kit.rs` and
  `ui/task_panel.rs` already do, and write tier 1 as a UI test that finds each of the
  section's anchors with `cx.debug_bounds("<anchor>")` and asserts order, fixed copy and
  layout at one window width per size class. Run only those tests.
- **No theme file.** `spec.json` has `theme: null`. Use the app's existing styles for the
  Releases page and concept D (`DESIGN.md`) and the design's look; don't add new colours
  or sizes.
- **Search screens.** `find-task` and `find-build` have no way in from another screen:
  they are the app's Search (⌘K) with a task key or a build name typed. Lookups go
  through Search, not a new page.
- **Nightly names.** A nightly is named by CI's build number when CI gives one (like
  `20261203.1`), else `<yyyymmdd>.<nth run that day>`. Show `nightly <name>` on its own,
  and the bare number where a channel label already sits beside it ("Nightly beta
  20261203.1"); the CI run number is only a link.
- **Build details.** On build pages the facts sit beside the list when the page is at
  least 860px wide, and fold above it, closed to one line, below that. Older / Newer step
  through every build in the same channel in version order.
- **Big lists come from the daemon.** The build page's Your tasks / Other people's changes
  tabs, the New since previous / Everything scope and the filter are paged and filtered
  by the daemon; draw only the visible rows (GPUI `list` / `uniform_list`).
- **Not in the spec.** The "Touches your files" chip on the Other people's changes tab
  (`<build>.in-this-build.touches`) is anchored in the design but not modelled in the
  blueprint; build it as drawn.
- **Read-only.** Nothing on these screens changes data; every control navigates, filters
  or opens a link.

---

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
