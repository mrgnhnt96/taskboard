# Taskboard for iPhone

A SwiftUI app that shows the boards of one or more Macs and works them from the phone. It speaks the contract in
[docs/PHONE-API.md](../docs/PHONE-API.md) and nothing else.

There are no designed screens yet. What's here is the part under them.

## Build and test

You need Xcode 27 and [xcodegen](https://github.com/yonaskolb/XcodeGen). The Xcode project is generated and isn't checked in,
so run xcodegen again after adding, moving or removing a file.

```sh
cd ios
xcodegen generate
xcodebuild test -project Taskboard.xcodeproj -scheme Taskboard -destination 'platform=iOS Simulator,name=<a simulator>'
```

A build for a real iPhone is signed by hand with the team's `Taskboard iOS Development` profile, and a release with
`Taskboard iOS App Store`.

## Where things are

| Folder | What it does |
| --- | --- |
| `Taskboard/Sign` | The phone's two keys, and signing a request with them |
| `Taskboard/Connect` | Pairing, finding the Mac, the pinned certificate, and the event stream |
| `Taskboard/API` | Every read and action the contract has, and its errors |
| `Taskboard/Models` | What the Mac answers |
| `Taskboard/Store` | The Macs side by side, what a screen shows of each, and the copy saved for next time |
| `Taskboard/StandIn` | A Mac made of the contract's fixtures, for previews and tests |

A screen asks a `MacStore` for what it shows, such as `store.goals(.running)`, and holds on to it while it's visible. That
fills from the saved copy at once, reads from the Mac, and then follows its events. `store.perform(.pause("G3"))` does
something on the Mac now, or throws. Nothing is kept to send later.

## Rules that differ by build

| | Simulator, debug | iPhone, debug | Release |
| --- | --- | --- | --- |
| Keys | Software, and the Mac is told so | Secure Enclave | Secure Enclave |
| `http://localhost` | Yes | Yes | No |
| Stand-in Mac and fixtures | Yes | No | No |

A Mac without a team signature is the only one that takes software keys, so a simulator can't be paired with a released Mac app.

## The stand-in Mac

`Macs.standIn()` gives a preview a connected Mac with the fixtures' goals and tasks. In a test, make a `StandInMac` to also say
events, drop the stream, move to another network or refuse a request. It checks signatures and answers in the same order as
the real one. The fixtures are read from `docs/phone-api`, so a change to the contract shows up in these tests.
