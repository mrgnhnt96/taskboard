# Releasing Taskboard

Taskboard ships the way Midna does: CI builds the version tag for every platform (a signed and
notarized Mac app in a DMG, a Windows zip, and a Linux AppImage and `.deb`) and publishes them in one
GitHub release. If any platform fails, nothing is published. The website (`site/`, taskboard.mrgnhnt.com)
points its Download button at the newest release with a DMG, betas included.

## Cut a release

Run it in a checkout of `main` (a beta can also go from a `release/*` branch) with nothing uncommitted:

```sh
tb release cut v1.1.0          # public release, from main
tb release cut v1.2.0-beta.1   # beta (prerelease)
```

`tb release cut` refuses any other branch, fast-forwards the checkout to origin's copy of it, then
runs the project's release script, `scripts/release.sh`, with the name. It records the release on
the board, holding every done task in Unreleased, only if the script exits 0, and prints the
release's workflow run once GitHub has started it. With no done task in Unreleased it refuses
before running the script.

You need:

- the project set up for releases, once: `tb project set taskboard --releases on --release-script
  scripts/release.sh`. Without a release script, `tb release cut` only records the release on the board: no
  version bump, tag or CI run.
- the release deploy key at `~/.ssh/taskboard-release` (or `TB_RELEASE_DEPLOY_KEY`), because
  `main` only takes PRs and the release commit is the one direct push. README.md, "Developing",
  says how to make it.
- `gh`, signed in, when a failed release is cut again (it deletes the failed run's GitHub release).

Don't run `scripts/release.sh` yourself: without `TB_RELEASE` (which `tb release cut` sets) it
stops and tells you to run `tb release cut`. `--force` runs it without the board, for when the
board is down, on the same branches (`main`, or `release/*` for a beta); record the release
afterwards with `tb release cut <name> --no-script`.

`release.sh` checks the version is newer than the last one (`scripts/newest-version.py`): a public
release than the last public one, a beta than every tag. It writes the version into
`Cargo.toml`/`Cargo.lock` (`scripts/set-version.sh`), sets the Claude Code plugin's version from a
hash of its files (`scripts/plugin-version.sh`), commits, tags `vX.Y.Z` and pushes the branch and
tag together, then starts `.github/workflows/release.yml` for the tag. Its jobs `mac`, `windows`
and `linux` run side by side, and `publish` runs only when all three passed.

`mac`, on a `macos-15` runner:

1. checks the files' version matches the tag, and the plugin's matches its files
2. imports the Developer ID certificate into a throwaway keychain
3. `packaging/build-app.sh` (Developer ID signed, hardened runtime), which also bundles the latest
   official simslim and avdslim releases (`packaging/fetch-slim-tools.sh` verifies them; a failed
   download or check fails the build)
4. `packaging/notarize.sh` (App Store Connect API key), staples
5. packs the stapled app as `Taskboard-<version>.app.tar.gz`, for the app's updater
6. `scripts/build-dmg.sh` (branded window, `packaging/assets/dmg`), signs, notarizes and staples
   the DMG

`windows` is `.github/workflows/package-windows.yml`, on `windows-2022` runners:

1. checks the files' version matches the tag
2. `packaging/windows/build.sh --zip` builds `Taskboard-<version>-windows-x64.zip`. It isn't signed,
   so Windows warns on the first run (`docs/INSTALL-windows.md`)
3. on a second runner that built nothing, `packaging/windows/install-check.ps1` installs the zip,
   runs the startup entry as signing in does, installs it over an older version while that's
   running, and uninstalls it

`linux` is `.github/workflows/package-linux.yml`, on `ubuntu-24.04` runners:

1. in an Ubuntu 22.04 container, so the files run on systems that old, checks the files' version matches
   the tag
2. `packaging/linux/build.sh` compiles, then signs the app with [the update key](#the-update-key) and
   packs `Taskboard-<version>-linux-x86_64.AppImage` and `Taskboard-<version>-linux-x86_64.deb`. The
   board takes the owner's clicks only from an app signed this way
3. on machines that built nothing, `packaging/linux/install-check.sh` installs each file, opens it under
   X11 and Wayland, ends the session and starts it again, installs it over an older version while that's
   running, offers it an update signed with the wrong key, and uninstalls it. The `.deb` is tried on Ubuntu
   24.04, the AppImage there and in a Fedora container

`publish` signs [the Linux update feed](#the-linux-update-feed), checks every file is there, then
publishes the GitHub release with `Taskboard-<version>-macos-arm64.dmg`, the `.app.tar.gz`, the Windows
zip, the AppImage and its feed, the `.deb` and generated notes (betas as prereleases).

PRs that touch the Windows or Linux packaging run `package-windows.yml` or `package-linux.yml` too, and
either can be started by hand on any branch. Without a tag they build and check the same way and publish
nothing. The Linux one then makes an update key of its own, never the real one, so it can also sign a
made-up next version and try the whole update.

## Check a release on clean Linux systems

After a release is out, check its Linux files the way someone who downloads them meets them:

```sh
gh workflow run check-release-linux.yml -f version=1.1.0
```

It must be the newest release. It checks the `.deb` on Ubuntu 24.04 and the AppImage there and on the
current Fedora, with `packaging/linux/install-check.sh`, which on each:

1. installs the newest Midna for Linux, Claude Code, then Taskboard from its release, and presses
   Install hooks in the app
2. tries to start a task from a Midna terminal, also by opening a `taskboard://…?do=start` link and
   the real app from there: the board and the app must refuse
3. presses Start in the app. Midna opens a terminal with the real Claude Code, which talks to
   `packaging/linux/stub-claude-api.py` instead of Anthropic, so it needs no account. Its own hooks
   must tell the board about the session, the prompt, a commit and the reply
4. signs out and in, does the same under Wayland, installs over a running copy and uninstalls

On other runners it starts from the release's own source built as 0.0.1, which must find this release
in our real list. The AppImage refuses the release with a byte changed, then updates itself to the real
one; the `.deb` says it's out. That build is only ever an artifact of the run: never publish it.

Screenshots of each step are in the run's artifacts. A PR that changes the check runs it on the newest
release that has Linux files.

## When a release fails

If `release.sh` stops (wrong branch, a dirty tree, an old version, a rejected push), nothing is
recorded: fix what it says and run `tb release cut` again with the same name.

If the workflow fails after the tag is pushed for a reason outside the code (a runner, Apple's
notary), re-run its failed jobs on GitHub: the files of a platform that passed are kept for 7 days.
Otherwise mark the release failed, then cut the same name again:

```sh
tb release fail R12
tb release cut v1.1.0
```

`tb release fail` puts the release's tasks back in Unreleased and frees its name. The next cut of
that name sets `TB_RELEASE_REPLACE`, so `release.sh` moves the tag to `HEAD`, deletes any GitHub
release the failed run published, and force-pushes the tag, which starts the workflow again.

## Updates

The app updates itself from the newest release that has its platform's file
(`crates/taskboard-app/src/updater.rs`); a release without it isn't offered.

**Mac**, from the `.app.tar.gz`: it checks the archive against GitHub's sha256 for it, unpacks it,
checks the app's signature, notarization and team, and swaps it in. It used to install from the DMG,
but mounting and unmounting a fresh DMG took about 14 seconds.

**Windows**, from the `-windows-x64.zip`: it checks the zip against GitHub's sha256, unpacks it
beside the install, checks it's Taskboard and the version the release names, moves the old files
aside and the new ones in, and restarts. If a file won't move, the old ones go back. The old files
are deleted at the next launch, since Windows won't delete a running program.

**Linux** has no notarization or publisher signature to check a new app by, so its updates come only
through a feed we sign. The AppImage's install checks the new AppImage against the feed, unpacks it beside
the install, checks it's Taskboard and the version the feed names, swaps the two folders in one step and
restarts. The `.deb` changes nothing: it says a new version is out
and links to its release.

## The Linux update feed

A release's Linux file has a feed beside it, `Taskboard-<version>-linux-x86_64.AppImage.json`:

```json
{
  "version": "1.1.0",
  "file": "Taskboard-1.1.0-linux-x86_64.AppImage",
  "size": 81234567,
  "sha256": "lowercase hex",
  "system": "linux",
  "arch": "x86_64",
  "signature": "base64 ed25519 signature"
}
```

The signature is ed25519 over exactly these lines, each ending in a line break, so every field is signed:

```
taskboard-update-v1
version=1.1.0
file=Taskboard-1.1.0-linux-x86_64.AppImage
size=81234567
sha256=…
system=linux
arch=x86_64
```

The app (`crates/taskboard-app/src/update_feed`) checks it with the public key compiled in from
`TASKBOARD_UPDATE_PUBKEY`. It refuses a feed that's unsigned, signed with another key, changed or for
another system, passes over a version that isn't newer, and refuses a file whose size or sha256 isn't
the feed's. A build made without the key never updates.

`publish` signs the feed: `packaging/sign-linux-feed.sh` writes it, then checks it the way the app does. It fails, and nothing is published, when either key is missing or they
aren't a pair. `packaging/release-tool` does the signing, and compiles the app's own
`update_feed/signed.rs`, so the two can't disagree on the format. No other code reads the secret key.

### The update key

`packaging/gen-update-key.sh` made the pair in `~/.config/taskboard-release` (folder 700, files 600):
`update-ed25519.key`, the secret half, and `update-ed25519.pub`. It's Taskboard's own, not Midna's. The
script never replaces a key that's there, and nothing prints the secret half.

Keep a copy of the secret half somewhere safe: GitHub never gives a secret back, and installed apps
trust no other key. If it's lost, or someone else gets it, everyone on Linux has to download a build
with a new key by hand.

The repository has both halves. To set them again, from the files:

```sh
gh secret set TASKBOARD_UPDATE_KEY < ~/.config/taskboard-release/update-ed25519.key
gh variable set TASKBOARD_UPDATE_PUBKEY < ~/.config/taskboard-release/update-ed25519.pub
```

## Repository secrets and variables

The same Apple credentials as Midna's release workflow, which only the `mac` job uses, and Taskboard's
own update key, which the `linux` job signs the app with and `publish` the feed.

| Name | Kind | What |
|---|---|---|
| `DEVELOPER_ID_CERTIFICATE` | secret | base64 of the Developer ID Application `.p12` |
| `DEVELOPER_ID_CERTIFICATE_PASSWORD` | secret | its password |
| `APP_STORE_CONNECT_API_KEY` | secret | contents of the `AuthKey_<id>.p8` (notarization) |
| `DEVELOPER_ID_IDENTITY` | variable | `Developer ID Application: Morgan Hunt (U2G2XV3688)` |
| `APP_STORE_CONNECT_KEY_ID` / `APP_STORE_CONNECT_ISSUER_ID` | variable | the API key's ids |
| `TASKBOARD_UPDATE_KEY` | secret | contents of `~/.config/taskboard-release/update-ed25519.key` |
| `TASKBOARD_UPDATE_PUBKEY` | variable | contents of `update-ed25519.pub`; signing checks it's the secret's other half |

## By hand (no CI)

The same steps as the workflow, for a build when CI can't run. The Windows zip needs a Windows
machine (Git Bash, Rust and the Visual Studio C++ build tools), and the Linux files an x86_64 Ubuntu 22.04
one (Rust, and `packaging/linux/deps.sh` run as root):

```sh
packaging/windows/build.sh --version 1.1.0 --out dist/1.1.0 --zip   # dist/1.1.0/Taskboard-1.1.0-windows-x64.zip
```

On the Linux machine, with the update key pair copied to `~/.config/taskboard-release`:

```sh
KEY=~/.config/taskboard-release/update-ed25519
export TASKBOARD_UPDATE_PUBKEY="$(cat $KEY.pub)"
packaging/linux/build.sh --version 1.1.0 --out dist/1.1.0 --key $KEY.key   # the AppImage and the .deb
packaging/sign-linux-feed.sh $KEY.key 1.1.0 dist/1.1.0/Taskboard-1.1.0-linux-x86_64.AppImage   # its .json
```

Copy the zip and the three Linux files to the Mac, then there:

```sh
packaging/build-app.sh --version 1.1.0 --out dist/1.1.0   # Developer ID signed when the cert is in the keychain
packaging/notarize.sh dist/1.1.0/Taskboard.app            # OPT-IN: uploads to Apple, then staples
(cd dist/1.1.0 && COPYFILE_DISABLE=1 tar -czf ../../Taskboard-1.1.0.app.tar.gz Taskboard.app)
./scripts/build-dmg.sh dist/1.1.0/Taskboard.app Taskboard-1.1.0-macos-arm64.dmg
codesign --force --timestamp --sign "Developer ID Application: Morgan Hunt (U2G2XV3688)" Taskboard-1.1.0-macos-arm64.dmg
xcrun notarytool submit Taskboard-1.1.0-macos-arm64.dmg --keychain-profile taskboard-notary --wait
xcrun stapler staple Taskboard-1.1.0-macos-arm64.dmg
gh release create v1.1.0 Taskboard-1.1.0-macos-arm64.dmg Taskboard-1.1.0.app.tar.gz \
  Taskboard-1.1.0-windows-x64.zip Taskboard-1.1.0-linux-x86_64.AppImage \
  Taskboard-1.1.0-linux-x86_64.AppImage.json Taskboard-1.1.0-linux-x86_64.deb \
  --title "Taskboard 1.1.0" --generate-notes --latest   # a beta: --prerelease --latest=false
```

`COPYFILE_DISABLE=1` keeps AppleDouble `._` files out of the archive; they break the signature.
Build from a commit whose version files already say 1.1.0 (`scripts/set-version.sh`), or the
app reports the wrong version. Without a `v1.1.0` tag, `gh release create` tags the default
branch's latest commit. `notarize.sh` uses the
keychain profile `taskboard-notary` locally
(`xcrun notarytool store-credentials taskboard-notary --apple-id … --team-id U2G2XV3688`).

## DMG window

`scripts/dmg-settings.py` places the icons; `packaging/assets/dmg/background.svg` is the
background. After changing it, run `scripts/render-dmg-background.sh` (ImageMagick) and commit
`background.tiff`.

## Website

`site/` is one static page, deployed to GitHub Pages by `.github/workflows/site.yml` on pushes
to `main` that touch it. `site/CNAME` holds the domain.
