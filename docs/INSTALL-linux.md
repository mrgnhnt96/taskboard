# Installing Taskboard on Linux

Taskboard for Linux comes as an AppImage, which installs into your home folder and updates itself, and
as a `.deb` for Ubuntu and Debian, which `apt` installs for everyone on the computer.

**Needs:**

- a 64-bit Intel or AMD computer (x86_64) with glibc 2.35 or newer, which Ubuntu has from 22.04 on.
  Each release is tried on Ubuntu 24.04 and the current Fedora;
- a desktop that runs X11 or Wayland, and a Vulkan driver (Mesa's, or your graphics card's own);
- systemd, which keeps the board running while the window is closed.

Taskboard shows the Claude Code sessions running in the Midna terminal app, so install
[Midna](https://github.com/mrgnhnt96/midna/releases) and Claude Code too.

## 1. Download

Open the [releases page](https://github.com/mrgnhnt96/taskboard/releases). From the newest release with Linux files,
download one of these under Assets. Betas are marked **Pre-release**.

| File | Pick it when |
|---|---|
| `Taskboard-<version>-linux-x86_64.AppImage` | you want it to update itself, or you aren't on Ubuntu or Debian |
| `Taskboard-<version>-linux-x86_64.deb` | you want `apt` to look after it |

Install one of them, not both: each sets up the board's service for itself, so they'd take turns at it.
The `.AppImage.json` beside them is what the app checks an update against; you don't need it.

## 2. Install

**The AppImage.** Let it run as a program (in the file manager: right-click ▸ **Properties**), then open
it. In a terminal, from the folder you downloaded it to:

```sh
chmod +x Taskboard-*-linux-x86_64.AppImage
./Taskboard-*-linux-x86_64.AppImage
```

It copies itself into `~/.local/share/com.mrgnhnt.taskboard` and starts that copy, with no administrator
rights. You can then delete the file you downloaded.

**The .deb**, from the folder you downloaded it to:

```sh
sudo apt install ./Taskboard-*-linux-x86_64.deb
```

It goes into `/usr/lib/taskboard`. Open **Taskboard** from the applications menu.

## 3. First run

The first time it opens, Taskboard writes a systemd user service,
`com.mrgnhnt.taskboard.daemon.service`, and starts it. That's the board itself: it runs from then on
whenever you're signed in, with or without the window. The AppImage's copy also:

- adds **Taskboard** to the applications menu, which opens `taskboard://` links too;
- links `~/.local/bin/tb` to its `tb`, unless you have another `tb` there.

The `.deb` brings its own menu entry, `/usr/bin/tb` and `/usr/bin/taskboard`.

From now on, open Taskboard from the applications menu. The board takes your clicks only from a window
you opened yourself: one started from a Midna terminal or by Claude is refused, because an agent could
have started it.

The board's data lives in `~/.config/taskboard`. Coming from the old Python board? Follow
[CUTOVER.md](CUTOVER.md), whose commands are for a Mac. On Linux, `taskboardd` is in
`~/.local/share/com.mrgnhnt.taskboard` (AppImage) or `/usr/lib/taskboard` (`.deb`), and
`systemctl --user stop com.mrgnhnt.taskboard.daemon.service` stops the board.

## 4. The `tb` command and the Claude Code plugin

`tb` is the command-line tool that agents, and you, use to talk to the board. Try `tb --help`. If the
AppImage's `tb` isn't found, `~/.local/bin` isn't on your `PATH`. Ubuntu adds it at sign-in once the
folder exists, so sign out and in again; elsewhere, add it in your shell's startup file.

The Claude Code plugin reports turns, commits, checkpoints and questions back to the board. Click the
status line at the foot of the app's sidebar, then **Install hooks**. A message says **Hooks
installed**. If the status line later says **Hooks are out of date**, as it can after an update, click
it and then **Reinstall hooks**.

From a terminal, `tb install-hooks --plugin ~/.local/share/com.mrgnhnt.taskboard/plugin` does the same;
for the `.deb` the folder is `/usr/lib/taskboard/plugin`.

## 5. Updates

Both kinds check for a new version by themselves. Settings ▸ System ▸ **Update** shows the state, and
**Check now** checks right away. A beta version gets every release, betas included; a public version
only gets public releases.

**The AppImage** downloads the new version in the background, then shows *<version> ready* with
**Restart to update**, which swaps the files, restarts the board and reopens the app. It installs only
what we signed: a file that's unsigned, signed by someone else, changed or incomplete is refused, the
version you have stays, and Settings says why. To update by hand, open the newer AppImage.

**The .deb** never changes its own files. It shows *<version> is out* with **Download**, which opens the
release's page. Install the new `.deb` the way you did the first. That restarts the board; quit
Taskboard and open it again to get the new window.

## 6. Uninstall

**The AppImage:**

```sh
~/.local/share/com.mrgnhnt.taskboard/taskboard-app --uninstall
```

It quits the app, stops the board, and removes the service, the menu entry, the `tb` link, Taskboard's
hooks in Claude Code's settings and everything it installed.

**The .deb:**

```sh
sudo apt remove taskboard
```

It does the same for everyone who's signed in. Anyone who isn't should run `taskboard --uninstall`
before it's removed; otherwise their service file and hooks stay behind, though the board no longer
starts.

Both leave your data in `~/.config/taskboard`: delete that folder for a clean slate. Installing again
without deleting it picks up where you left off. To remove the plugin too, run
`claude plugin uninstall task-board@taskboard` and `claude plugin marketplace remove taskboard` first.

## When something goes wrong

- **The AppImage says it can't mount, or names FUSE.** Install your distribution's `fuse3` package, or
  run it once without FUSE: `APPIMAGE_EXTRACT_AND_RUN=1 ./Taskboard-*-linux-x86_64.AppImage`. The copy it
  installs doesn't use FUSE.
- **"Taskboard is still running. Quit it, then open this again."** The AppImage couldn't close the
  Taskboard it's updating. Quit it and open the AppImage again.
- **The window doesn't open.** Run `vulkaninfo --summary` (in `vulkan-tools`): it should list a device.
  If it doesn't, install your graphics card's Vulkan driver, `mesa-vulkan-drivers` for most.
- **The board isn't answering.** `systemctl --user status com.mrgnhnt.taskboard.daemon.service` shows
  whether its service runs. If you switched it off, Taskboard says so and **Switch on** turns it back on.
- **Anything else.** The app's log is `~/.config/taskboard/app.log` and the board's is
  `~/.config/taskboard/server.log`.
