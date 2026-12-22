# Taskboard for iPhone

A SwiftUI app that shows the boards of one or more Macs and works them from the phone. It speaks the contract in
[docs/PHONE-API.md](../docs/PHONE-API.md) and nothing else.

The tabs, connecting a Mac, what's said of a lost connection, Needs me, Releases and each Mac's page follow the design in
[design/phone](../design/phone). So do writing something new, a goal's plan, ideas, goals, tasks, search and the backlog.

## Build and test

You need Xcode 27 and [xcodegen](https://github.com/yonaskolb/XcodeGen). The Xcode project is generated and isn't checked in,
so run xcodegen again after adding, moving or removing a file.

```sh
cd ios
xcodegen generate
xcodebuild test -project Taskboard.xcodeproj -scheme Taskboard -destination 'platform=iOS Simulator,name=<a simulator>'
```

A build for a real iPhone is signed by hand with the team's `Taskboard iOS Development` and `Taskboard iOS Alerts Development`
profiles, and a release with `Taskboard iOS App Store` and `Taskboard iOS Alerts App Store`. The Alerts ones are for the
notification service extension.

App Store Connect refuses a build with no icon. `packaging/make-icon.py` draws it, as it does the Mac app's:

```sh
packaging/make-icon.py --ios ios/Taskboard/Assets.xcassets/AppIcon.appiconset/AppIcon.png
```

It also refuses one that uses an API on Apple's
[required reason list](https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api)
without saying why. `Taskboard/PrivacyInfo.xcprivacy` gives the reasons: settings only the app reads (`CA92.1`), and the dates of
files in its own container (`C617.1`). The extension uses none of them. If it starts to, it needs a manifest of its own.

## Where things are

| Folder | What it does |
| --- | --- |
| `Taskboard/Sign` | The phone's two keys, and signing a request with them |
| `Taskboard/Connect` | Pairing, finding the Mac, the pinned certificate, and the event stream |
| `Taskboard/API` | Every read and action the contract has, and its errors |
| `Taskboard/Models` | What the Mac answers |
| `Taskboard/Store` | The Macs side by side, what a screen shows of each, and the copy saved for next time |
| `Taskboard/Theme` | The design's colours, type, spacing, icons, motion and haptics |
| `Taskboard/Parts` | What screens are made of: rows, buttons, notices, sheets, the goal thread, Undo |
| `Taskboard/Frame` | The tabs, New, which Macs are shown, and lost connections |
| `Taskboard/Needs` | What waits on the owner: the list, each item's page, and what was handled for them |
| `Taskboard/Releases` | What isn't released yet, cutting a release, and following one |
| `Taskboard/MacPages` | Each Mac: how it's reached, its hours and usage, its alerts, and disconnecting it |
| `Taskboard/Connecting` | Scanning a Mac's code and waiting for its yes |
| `Taskboard/New` | Writing a new goal, task, idea or backlog item: the form, its saved drafts, and dictation |
| `Taskboard/Plan` | A goal's plan, from its first step to being run |
| `Taskboard/Ideas` | The Ideas tab, and an idea with its report and questions |
| `Taskboard/Goals` | The Goals tab, and a goal's page with its waves |
| `Taskboard/Tasks` | A task's page |
| `Taskboard/Backlog` | The backlog, an item's page, and what was dropped today |
| `Taskboard/Search` | Finding goals, tasks and backlog items on the shown Macs |
| `Taskboard/Work` | What goals, tasks and backlog items share: how each one stands, the page's frame, doing something, choosing a time, and showing an attached file |
| `Taskboard/Alerts` | Notifications: the token, answers from the lock screen, taking them back, and the badge |
| `AlertExtension` | The notification service extension: puts a question's answers on its buttons before iOS shows it |
| `Taskboard/StandIn` | A Mac made of the contract's fixtures, for previews and tests |

A screen asks a `MacStore` for what it shows, such as `store.goals(.running)`, and holds on to it while it's visible. That
fills from the saved copy at once, reads from the Mac, and then follows its events. `store.perform(.pause("G3"))` does
something on the Mac now, or throws. Nothing is kept to send later.

A tab is a `TabPage`: it has the header, the banners and the way back to the top. `Together` makes one list of the same list on
each Mac that's shown. `Frame` is in the environment: `sheet` opens one, `paths` has what's open in each tab, `offer(_:)` shows
Undo above the tabs, and `Lost.item(on:)` says why a thing's buttons are off. Take colours, type and spacing from `Theme`, and
pass `Animation.still(reduceMotion)` for anything that moves.

A plan's or an idea's page is a `WorkPage`: the head with its state, the way back, and the buttons at the bottom. Open one with
`frame.open(_:in:)`: a `PlanPlace` is a goal's plan, and an `IdeaPlace` an idea. `PlanReading` and `IdeaReading` decide what a
page says and which buttons it has, from what the Mac answered alone. `frame.write(.task)` opens the form for something new with
the draft that was left in it. Drafts are files in Application Support, and are never sent by themselves. The pages of
releases and Macs are a `DetailPage`, which has the same bar, or Cancel in place of the arrow.

A goal's, a task's or a backlog item's page is a `WorkFrame`. Open one with `frame.open(WorkPlace(mac, .goal("G3")))`.
`GoalStanding` and `TaskStanding` decide the state it's in from what the Mac answered alone. Its buttons
go through a `Doing`, which asks for Face ID where that's needed and keeps what went wrong with a way to try again.

A notification can start the app without opening it, and while the phone is still locked. The keys and the list of Macs can't be
read then: `macs.isLocked` says so, and `Frame.unlock()` reads them later. So a notification is taken back from what it carries
itself, and an answer opens a connection of its own instead of waiting for the event stream. A tap puts a `Place` in its tab's
path, which opens the page of what it's about. `PlaceScreen` lists the goals that are ready, for a notification about several.

## Rules that differ by build

| | Simulator, debug | iPhone, debug | Release |
| --- | --- | --- | --- |
| Keys | Software, and the Mac is told so | Secure Enclave | Secure Enclave |
| `http://localhost` | Yes | Yes | No |
| Pasting or opening a pairing link | Yes | Yes | No |
| Stand-in Mac and fixtures | Yes | No | No |
| Push notifications | Sandbox | Sandbox | Production |

A Mac without a team signature is the only one that takes software keys, so a simulator can't be paired with a released Mac app.

## Connect a simulator

A simulator has no camera. Copy the pairing link into it and choose Paste a link instead, or open it:

```sh
xcrun simctl openurl <simulator> '<pairing link>'
```

## The stand-in Mac

Start the app with `--stand-in` to look at a screen without a Mac. Add `one`, `new`, `work`, `down`, `offline`, `away` or
`denied` for a single Mac, the first one being connected, more plans and ideas, one that's lost, all lost, another network, or
no local network permission. `lost` loses the Macs after eight seconds, and `sideways` turns the phone. `page` makes
the file attached to Gift cards a saved page in place of a picture, and `big` makes it too big to send. `waiting`, `building` or
`out` puts the first Mac's release at that point, and `closed` ends its work hours:

```sh
xcrun simctl launch <simulator> com.mrgnhnt.taskboard.ios --stand-in down
```

`Macs.standIn()` gives a preview a connected Mac with the fixtures' goals and tasks. In a test, make a `StandInMac` to also say
events, drop the stream, move to another network or refuse a request. It checks signatures and answers in the same order as
the real one. The fixtures are read from `docs/phone-api`, so a change to the contract shows up in these tests.
