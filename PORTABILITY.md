# Portability

This is a list of what has been **run** and what has only been **compiled**, because those two words
get mixed together in a "supported platforms" section and the difference matters more here than in
most programs. The original ran on x86 and x64 Windows and its behaviour was measured there
(`MECHANICS.md`); everything below that line is this rebuild's own work on platforms where nobody has
looked at a window yet.

## What each target has had

`Checked` means `cargo check --all-targets --target …` is clean, which compiles the `cfg`-gated code
written for that platform - elevation, the error lookup, the locale - but proves nothing about
running it. `Tests` means the unit tests ran on that machine. The rules check
(`--mechanics-check`, the thing that says the implementation still matches the recorded evidence) is
Windows-only, because several of its rules are about Windows strings and the system error table.

| Target | Checked | Built | Tests | Package | Where |
|---|---|---|---|---|---|
| `x86_64-pc-windows-msvc` | yes | yes | yes, on a real desktop, plus CI | `.zip`, `.msi` | development machine, `windows-latest` |
| `aarch64-pc-windows-msvc` | yes | yes, cross-built in CI | **never** | `.zip`, `.msi` | the artefact's PE header says `Machine 0xAA64`, so it is an ARM64 image and not an AMD64 one with a label; nobody has executed it or run `msiexec` on it |
| `x86_64-unknown-linux-gnu` | yes | yes | yes, in Docker (`rust:1.100.1`, `LANG=C`) and on `ubuntu-latest` | `.deb`, `.tar.gz` | the `.deb` installs and `--version` runs in a clean `ubuntu:24.04` container; **no window has ever been opened on Linux** |
| `aarch64-unknown-linux-gnu` | yes | yes, on a native arm64 runner | no | `.deb`, `.tar.gz` | packaged, never installed, needs the hardware |
| `x86_64-apple-darwin` | yes | no | no | none | Intel macOS |
| `aarch64-apple-darwin` | yes | yes | yes, on `macos-latest` | `.app` in a `.zip`, `.dmg` | CI only; nobody has seen the window on a Mac, and the bundle is unsigned |
| `x86_64-unknown-freebsd` | yes | no | no | none | the brief named the BSDs; nothing here goes further than types |
| `aarch64-unknown-freebsd` | yes | no | no | none | as above |

A fourth word belongs in that list, because a package is not a running program either. Every row with a
`Package` entry has a file that a build machine produced and, in three of the six cases, never installed:
the Windows AMD64 `.msi` has been validated by WiX's ICE rules and never by `msiexec`, and the Linux and
macOS packages have never been put on a desktop at all. The packaging itself is the same code in CI and
locally - `packaging/linux-package.sh` and `packaging/macos-bundle.sh` - which is how the `.deb`'s
dependency list got checked in a clean container before any of it was published.

The first release is Windows AMD64. Windows ARM64 is the second target, and its binary has never been
executed by anyone, which is stated rather than hidden: if you have a Windows on ARM device and run
that build, an issue saying "it started" or "it did not, and here is the window" is the whole test.

`cargo check` is run for every triple above in CI (`portability` job), each on a runner near enough to
the target's system that the same `cfg` branches are compiled. Windows ARM64 additionally gets a
release build attempt, which is recorded rather than gated (`continue-on-error`) because whether a
hosted runner carries the ARM64 MSVC tools is one of the things this project does not know yet.

Not done on purpose: emulating `aarch64-linux` under `qemu-user` with `cross` to run the unit tests.
Those tests are the parsing, filtering, formatting and settings logic - pure code that a translated
CPU executes the same way, at the cost of several minutes of CI per push. The risk in ARM64 is in the
GUI and native calls, which emulation would not exercise meaningfully either. Real hardware or a short
cloud VM, when someone has one.

## What a first run on each platform is likely to show

In the order of how Windows-shaped each one looks. These are the places a person on a non-Windows
desktop will meet the port first, and none of them has been observed rather than reasoned about.

* **Elevation (`elevate.rs`).** On Windows this is `ShellExecuteExW` with the `runas` verb, which is
  the path that has actually been used. On macOS it shells out to `osascript … with administrator
  privileges`, on Linux and the BSDs it looks for the first of ten terminal emulators and puts `sudo`
  and the command line in it. The macOS branch and the Linux branch have never been executed anywhere:
  each terminal's flag syntax comes from its manual page, and the difference between `-e words` and
  `--command string` is the sort of thing only a real install answers. `pkexec` was dropped on request,
  which means a Linux desktop with none of those ten terminals - a tiling window manager with no
  terminal registered, say - cannot elevate at all: the program says so and tells the person to start
  it from a terminal with `sudo`. Whether that is the right message, and whether the ten terminals are
  the right ten, needs a Linux desktop to look at.
* **Theme detection (`locale.rs`).** It asks `gsettings`, which is GNOME. KDE answers through
  `kreadconfig6`, and a Wayland session with no `gsettings` daemon answers nothing, which currently
  reads as the Light theme. The workaround is real and documented: Preferences sets the theme and it is
  kept. The missing part is asking the desktop that is actually running, which is a small amount of code
  per desktop and needs each of them to test. Month names in the legacy `$$` format come from `%b`, so
  they need the locale in question to be installed on the machine - a container with only the `C`
  locale will show legacy rows' Date/Time differently from a normal desktop, which two tests used to
  mistake for a rule.
* **"Open on Server".** The menu item stays where the original put it, on every platform, because its
  own text already says what to type: a UNC path on Windows, a mounted path on macOS and Linux. What it
  lacked was the answer when someone types `\\server\share\file.log` somewhere that cannot open SMB by
  itself: the operating system replies "no such file or directory", which sends a person checking their
  spelling instead of mounting the share, so that case now says so. No SMB client is being written for a
  menu item, and the alternative - hiding the item off Windows - would take a working feature away from
  the platforms where a mounted path works fine.
* **Fonts.** The whole look is Courier New, and the row and column rhythm was measured against it.
  Where that font is not installed - Linux without `ttf-mscorefonts-installer` - egui substitutes
  another monospace face and the widths drift. The rules check measures colours and text, not pixel
  widths, so it stays green while this happens. A screenshot from a real Linux desktop is worth more
  here than a code change.
* **Wayland and high-DPI scaling.** Both are largely `winit`'s behaviour, which means they are ours the
  moment anyone runs the program. The original only ever saw Windows scaling; nothing in this repository
  has been looked at on a HiDPI Wayland session, and the file picker (`rfd`) on Wayland is its own
  question.

## Moving a row up

From the operating system you have, in this order, all of it reproducible from a source checkout:

```sh
cargo test                                  # the behaviour claims
cargo run -- --make-test-log /tmp/sample.log --format mixed --lines 2000
cargo run -- /tmp/sample.log                # the window: colours, columns, filters, follow
```

The second command writes a synthetic log carrying the documented edge cases - the 8192-character line
cap, an entry spanning two lines, an entry with no attributes, `fail` without `failover`, a legacy line
with too few groups, a line holding only the closing marker - so a comparison needs no real ConfigMgr
log full of hostnames and site codes. Add `--utf16` for a UTF-16LE file. Follow the test log from a
second terminal (`Get-Content`-style appending, or `cat >>` on anything else) to exercise the reader
that grew the byte-alignment bug this project's tests now cover.

Then report three things, which are what an issue needs in order to be acted on: the whole line from
`OSDFollow --version`, which rows or dialogs are wrong, and a screenshot of one that is. An issue that
says "it looks off on Linux" cannot be fixed; one with a screenshot of misaligned columns can.

If you have a Windows on ARM device: install `OSDFollow-<version>-windows-aarch64.msi`, or unzip
`OSDFollow-<version>-windows-aarch64.zip` and run it, say whether it started, and whether `--version`
prints `aarch64-pc-windows-msvc` (it should - the target triple is baked in at build time, not guessed at
run time).
