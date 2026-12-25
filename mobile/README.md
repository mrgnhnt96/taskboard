# Taskboard for iPhone

A Flutter app that shows the boards of one or more Macs and works them from the phone. It speaks the contract in
[docs/PHONE-API.md](../docs/PHONE-API.md) and nothing else. Its screens follow the design in [design/phone](../design/phone).
It's iPhone only.

It replaced an app written in SwiftUI, and has the same bundle ID, keys and saved list of Macs. An iPhone that updates from that
one stays paired, so don't change how any of the three is kept.

## Build and test

You need Flutter 3.50.0 and Xcode 27.

```sh
cd mobile
flutter analyze
flutter test
flutter run -d <a simulator>
```

The Swift that stays has tests of its own:

```sh
flutter build ios --simulator --debug
xcodebuild test -workspace ios/Runner.xcworkspace -scheme Runner -destination 'platform=iOS Simulator,name=<a simulator>' \
  -parallel-testing-enabled NO
```

A build for a real iPhone is signed by hand with the team's `Taskboard iOS Development` and `Taskboard iOS Alerts Development`
profiles, and a release with `Taskboard iOS App Store` and `Taskboard iOS Alerts App Store`. The Alerts ones are for the
notification service extension. All four need the app group `group.com.mrgnhnt.taskboard.ios`, which both App IDs have. A profile
made again without it signs nothing.

App Store Connect refuses a build with no icon. `packaging/make-icon.py` draws it, as it does the Mac app's. From the top of the
repository:

```sh
packaging/make-icon.py --ios mobile/ios/Runner/Assets.xcassets/AppIcon.appiconset/AppIcon.png
```

It also refuses one that uses an API on Apple's
[required reason list](https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api)
without saying why. `ios/Runner/PrivacyInfo.xcprivacy` gives the reasons: settings only the app reads (`CA92.1`), and the dates of
files in its own container and in the app group's (`C617.1`). The notification extension uses none of them. If it starts to, it needs a manifest of its own.

## Shape

**State** is `ChangeNotifier`s, listened to with `ListenableBuilder`. `Macs` has the list of Macs, and a `MacStore` for each. A
screen asks a store for what it shows, such as `store.goals(GoalState.running)`, holds on to it while it's visible and disposes
of it after. That fills from the saved copy at once, reads from the Mac, and then follows its events. Nothing asks the Mac on a
timer. `store.perform(Act.pause('G3'))` does something on the Mac now, or throws a `MacError`. Nothing is kept to send later.
`World` is what the app gets from outside: keys, files, the network and how long it waits. Tests and the stand-in Mac bring
their own.

**Screens** are all a `PageFrame`. It has the bar, the coloured head, the actions, Search and the notice of a lost Mac, and lays
them out for an iPhone on its side and for the largest text. Give it slivers, so that long lists are made as they scroll.
`Together` makes one list out of the same list on each Mac that's shown, and `rowsOf` its rows. Colours, sizes, type and motion
come from `lib/theme`, which has the values of [theme.tokens.json](../design/phone/theme.tokens.json). For an action that can be
taken back, `Frame` keeps the Undo.

**Routing** is Flutter's own `Navigator`, one for each tab, so each tab keeps its place. What's open is a list of places in
`Frame`, and not a URL. A debug build also takes a pairing link through Flutter's deep links.

**Numbers in text**, as `T12`, `G3` or `B7`, are links to what they stand for. `Words` makes them, on the Mac that the page is on
(`Place.mac`). Text that can be about more than one Mac goes in a `RefsOn` for its own. A number in a button or a row does what
the button does.

**What an agent wrote** goes in a `Said`, not a `Words`: it shows the Markdown marks as they were meant (bold, code, bullets,
headings and web links). What was printed stays as it was printed.

**Packages** are few on purpose: `crypto` for SHA-256, `clock` so Slate can set the time that's shown, `timezone` for a Mac's own
hours when the phone is in another zone, `material_ui`, which is where Flutter's own Material widgets live now, `cupertino_ui` for
iOS's own slide between pages, and `slate_flutter`, pinned to a commit. Everything else is Flutter's and Dart's
own libraries.

**Fonts** are the Mac app's own files, through the link `fonts`. Flutter registers them from `pubspec.yaml`, so `Info.plist`
doesn't list them.

| Folder | What it does |
| --- | --- |
| `lib/native` | The Dart side of the Swift below |
| `lib/sign` | What a request's signature covers, and its headers |
| `lib/connect` | Pairing, finding the Mac on Wi-Fi or Tailscale, the pinned certificate, and the event stream |
| `lib/api` | Every read and action the contract has, and its errors |
| `lib/models` | What the Mac answers |
| `lib/store` | The Macs side by side, what a screen shows of each, and the copy saved for next time |
| `lib/theme` | Colours, type, sizes, motion and glyphs |
| `lib/parts` | Buttons, rows, notices, sheets, Undo and a goal's thread |
| `lib/frame` | The page frame, the tabs, which Macs show, and what's said when one is lost |
| `lib/compose` | Writing something new: its drafts, what's dictated, and sending it |
| `lib/plan` | What a goal's plan says and can do now |
| `lib/ideas` | What an idea's report says and asks |
| `lib/work` | How far a goal and a task are, what can be done to them, a goal's tasks with their filter, and searching |
| `lib/alerts` | The push token each Mac gets, what's taken back, the badge, and a tapped notification |
| `lib/connecting` | Scanning the code and connecting a Mac |
| `lib/screens` | The tabs, and the pages opened from them |
| `lib/start` | Opens the app |
| `lib/stand_in` | A Mac made of the contract's fixtures, for simulators and tests |
| `ios/Runner` | The app's Swift: the channels Dart talks to, and answers from the lock screen |
| `ios/Shared` | The Swift under those: keys and signing, finding a Mac and sending it a request, dictation, and notifications |
| `ios/AlertExtension` | The notification service extension: puts a question's answers on its buttons, and the Mac's name and picture on every notification, before iOS shows it |
| `ios/RunnerTests` | The Swift's tests |
| `slate` | The [Slate](https://github.com/mrgnhnt96/slate) project and its tests |

## What stays Swift

| What | Why | Where |
| --- | --- | --- |
| The phone's two keys, Face ID and the Keychain | The Secure Enclave is only reachable from Swift. The private keys never reach Dart, which sends the bytes to sign and gets a signature | `Keys` channel, over `ios/Shared/Sign` |
| Bonjour and network changes | They need Apple's Network framework | `Network` channel, over `ios/Shared/Connect/Surroundings.swift` |
| The camera that reads the pairing code | It needs AVFoundation | `Camera` channel, and its view |
| Pictures and files for new work, and what's copied | iOS's pickers, the camera and the clipboard are only reachable from Swift. It writes a copy among the drafts and hands Dart the path, never the bytes | `Pick` channel |
| A Mac's photo, cut to a square, and the emoji keyboard | They're iOS's own too. Dart gets a small JPEG, or the emoji | `Pick` channel, over `ios/Runner/FacePicker.swift` |
| Folders with file protection, and no backup | Dart can't set either. Swift makes the folders, and what Dart writes in them inherits both | `Phone` channel |
| The phone's name and model, and how it was launched | | `Phone` channel |
| The notification service extension | iOS runs it without the app | `ios/AlertExtension` |
| Answers from the lock screen | iOS gives the app a few seconds in the background, too short to count on starting Flutter | `ios/Runner/MacSender.swift` and `Alerts.swift`, see below |
| The push token, what's in Notification Centre, and the badge | They need Apple's UserNotifications framework | `Alerts` channel, over `Alerts.swift` |

The Xcode project is kept by hand. After adding, moving or removing a Swift file, do the same in `ios/Runner.xcodeproj`.

### Answers from the lock screen

A small native sender posts them. iOS may start Flutter beside it, but the sender uses none of it and doesn't wait. For each answer it:

1. reads the saved list of Macs,
2. finds the Mac on Wi-Fi or Tailscale,
3. checks its pinned certificate,
4. signs the answer with the request key and posts it.

When the answer doesn't get there, a notification says so and has Try again. Swift also takes a notification back when the
Mac's push says so, and sets the badge after it. Everything else about notifications is Dart, in `lib/alerts`.

`xcrun simctl push` sends a simulator the contract's pushes (`docs/phone-api/pushes.json`). It never runs the notification
extension, so a question's options show only as the numbered buttons, and no Mac has its nickname or picture. It can't deliver a push that takes notifications back
either: the simulator won't start an app in the background for one. `AlertsTests` covers that.

So the list Dart writes has to stay in the form Swift reads. It's `Application Support/Macs/macs.json`, in the same form the
SwiftUI app wrote, and `ios/Runner/MacList.swift` is the sender's way to read it. `test/saved/macs.json` is a sample that a Dart
test and a Swift test both read and write back byte for byte. Change the form and both fail.

### A Mac's name and picture on notifications

The notification extension runs while the phone is locked, when it can't read the list. So Dart also writes `faces.json`, in the
folder of the app group, which can be read from the first unlock on. It has only each Mac's ID, the name to show and the picture,
and the photos are in `photos` beside it. Dart decides on the name: none for the only Mac while it has no nickname or picture, and
its own name when two have the same nickname. `test/saved/faces.json` is the sample that both sides read.

The extension finds the Mac by the push's `tb.mac` and puts the name before `tb.project`. A push from an older Mac app has no
project, and then the name stands alone.

The list and the keys can't be read while the phone is locked. The keys were made that way
(`WhenUnlockedThisDeviceOnly`), and changing it means pairing every Mac again. The answer buttons ask for Face ID or the
passcode first (`.authenticationRequired`), so the phone is unlocked by the time the sender runs.

## Rules that differ by build

| | Simulator, debug | iPhone, debug | Release |
| --- | --- | --- | --- |
| Keys | Software, and the Mac is told so | Secure Enclave | Secure Enclave |
| `http://localhost` | Yes | Yes | No |
| Pasting or opening a pairing link | Yes | Yes | No |
| Stand-in Mac and fixtures | Yes | No | No |
| Slate's server | Yes | Yes | Only when launched with a token |
| Push notifications | Sandbox | Sandbox | Production |

A Mac without a team signature is the only one that takes software keys, so a simulator can't be paired with a released Mac app.

## Connect a simulator

A simulator has no camera. Copy the pairing link into the app's field, or open it:

```sh
xcrun simctl openurl <simulator> '<pairing link>'
```

## The stand-in Mac

Start the app with `--stand-in` to use it without a Mac:

```sh
xcrun simctl launch <simulator> com.mrgnhnt.taskboard.ios --stand-in
```

That's two Macs that answer. Add any of these words after it:

| Word | What it shows |
| --- | --- |
| `one` | A single Mac |
| `new` | The first Mac being connected |
| `down` | The last Mac doesn't answer |
| `offline` | No Mac answers |
| `away` | The phone is on another network |
| `denied` | The app may not use the local network |
| `lost` | The Macs stop answering after 8 seconds |
| `sideways` | The phone is turned |
| `closed` | It's outside work hours, so an answer can wait for them |
| `settled` | Nothing needs the owner |
| `busy` | The first Mac has a goal of 100 tasks, smaller ones in every state, a backlog, and releases of three projects |
| `asks` | With `busy`: Midna asks on the Mac before it closes a working agent's terminal, and the answer is no 10 seconds later |
| `flooded` | With `busy`: more waits on the owner than a page holds, and what the goals wait for comes last |
| `many` | Eleven projects on the two Macs, one of them without a checkout |
| `unplanned` | The first plan fails, and works when it's tried again |
| `problem` | The first plan has something in the way of running it |
| `mute` | The app may not listen |
| `unseen` | The app may not use the camera |
| `copied` | A picture was copied, so it can be pasted |
| `picks` | iOS's own pickers, camera and clipboard are asked. Without it, attaching gives made-up pictures and files |
| `tapped-T12` | The contract's push about T12 was tapped, or `tapped-idle` the one that says agents are idle |

`STAND_IN="one down"` in the app's environment does the same, for tools that can't pass arguments.

It checks signatures and answers in the same order as the real one. In a test, make a `StandInMac` to also say events, drop the
stream, move to another network or refuse a request. The fixtures are read from `docs/phone-api`, so a change to the contract
shows up in these tests.

## Slate

[Slate](https://github.com/mrgnhnt96/slate) lets an agent see and drive the app. `main` starts it with one call. In a release
build it opens no port unless the app is launched with a token in its environment, which only a Mac with the phone attached can
do. `scripts/no-port.sh <simulator>` proves it on a release build.

```sh
flutter build ios --simulator --debug
xcrun simctl install booted build/ios/iphonesimulator/Runner.app
SIMCTL_CHILD_STAND_IN=" " slate connect --simulator com.mrgnhnt.taskboard.ios --as phone
slate drive --to phone --steps slate/start.slate --out build/slate
```

`start.slate` drives the frame, `needs.slate` the Needs me screens, `new-work.slate` what's written, planned and thought up,
`new-project.slate` which project it's for (with `many`), `attach.slate` its pictures and files (with `copied`),
`planned-task.slate` a prompt that becomes one task,
`plan-again.slate` a plan that can't run yet, `work.slate` goals, tasks, the backlog and search, `releases-macs.slate`
releases, and each Mac's hours, usage and alerts, `mac-names.slate` a Mac's nickname and picture, `alerts.slate` turning notifications on, and `alerts-tapped.slate` what a tapped one opens.
`search.slate` opens Search from every kind of screen, `goal-filter.slate` filters a goal of 100 tasks, and `plan-failed.slate`
and `plan-problem.slate` show plans that went wrong. `down.slate`, `lost.slate`, `offline.slate`, `away.slate` and
`denied.slate` show Macs that can't be reached, and `settled.slate` a day when nothing needs the owner. The top of each says
what to put in `STAND_IN`. Open the app again before each run, since what a run sends stays sent.

### Naming what Slate finds

Everything a person can tap, type in, scroll or read a state from has a `Semantics(identifier: …)`.

- Write it in lowercase words with dashes, naming what the thing is and not how it looks or what it says: `pair-link`, not
  `blue-button` or `connect-your-mac`.
- Start with the kind of thing for the ones that come in a set: `tab-goals`, `filter-running`, `sheet-new`.
- End a row's with the board's own reference as it's written there: `goal-G3`, `task-T12`, `question-N7`, `mac-<the Mac's id>`.
- Two Macs can both have a `G3`. Wrap what belongs to a Mac in `mac-<id>`, and find it with `#goal-G3 in #mac-<id>`.
- A part of a page has the part's name alone: `#title in #page-goal`.
- What a design in `../design` names keeps that name, dots and all: `mac.actions.edit`. Slate finds it with
  `[id=/^mac\.actions\.edit$/]`.
- A row that's one button is one node, as VoiceOver reads it. Its text has every line of the row.
- The page that's open is `page-<name>`, and its list `list-<name>`, so a test can wait for the one and scroll the other.
- Keep an identifier once a `.slate` test uses it. It isn't text, so it's never translated or reworded.
