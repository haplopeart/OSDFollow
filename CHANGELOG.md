# Changelog

Versions are `x.y.z`. The `z` moves with every published build; `y` and `x` only when something is
decided about compatibility, not when a fix happens to land. The scheme started at 1.0.1 because the
first public import was labelled 0.1.0 and nothing about the program's behaviour has stayed at
"placeholder version".

## 1.0.1 - 2026-12-19

### Added

* `--version` / `-V` prints the version, the edition, the commit the binary was built from and the
  target triple it was built for. The About dialog shows the same commit and target under the version,
  so a report can say which of several binaries with one number someone is holding.
* `--make-test-log out.log` writes a synthetic log and exits, with `--format markup|legacy|plain|mixed`,
  `--lines N` and `--utf16`. It carries the documented edge cases - the 8192-character line cap, an
  entry spanning two lines, an entry with no attributes, `fail` without `failover`, a legacy line with
  too few groups, a line holding only the closing marker - so a comparison run, a scale test or a
  boundary test needs no real ConfigMgr log full of hostnames and site codes.
* Error Lookup asks Windows for the text with `FormatMessageW`, as the original did, so any code with a
  message resource on the machine answers. The built-in list stays for the WMI codes `FormatMessageW`
  cannot reach and for builds that are not running on Windows.
* A window and shell icon, drawn by `assets/make-icon.ps1` from one set of numbers: `OSDFollow.ico`
  (16 to 256 px), `OSDFollow.icns` and the PNG the window icon is decoded from, so the window and the
  file cannot disagree. The design is this rebuild's own.
* The About dialog carries the repository link and the sponsorship links, and the build is labelled the
  **Angry Young Man** edition.
* CI (`.github/workflows/ci.yml`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` on
  Windows, `cargo test` on Windows, Ubuntu and macOS, and the rules check on Windows.
* Boundary tests over the reader: every prefix of a real log parses, the same log reads alike in
  1-byte to 65 537-byte blocks, a random stream of fragments never panics and never escapes the line
  cap, and a corrupt `settings.json` falls back to defaults instead of stopping the window.
* An optional release notice, off until turned on in **Preferences → New versions**: one HTTPS request
  a day for the name of the newest release, a line in the status bar and the About dialog, and a link to
  the release page. No install identifier, no host or user name, no paths, no log content, no download.
  Windows only, through the system's own HTTP stack, so no TLS library joins the dependency tree and the
  machine's proxy and certificate policy is respected. Self-update is not implemented - see the README
  and issues #2 and #5 for why not yet. The check is a flag away for a single run too: **`--offline`**
   skips it whatever the preference says, which is for the comparison against the original where the
   outbound traffic is itself what someone is measuring - the preference cannot do that, because it is
   written to disk and changes the machine rather than the run. An elevated restart carries it.
* Property tests over the two surfaces that open files somebody else wrote: any bytes decoded at any poll
  boundary say what one read of the same file says, any sequence of log-shaped fragments reads the same
  line at a time as it does as a whole file, and any bytes - or valid JSON whose values are all the wrong
  type - leave `settings.json` in a state the interface can read. `quickcheck` shrinks a failure to the
  input that caused it, which the fixed-seed boundary tests above cannot.
* `fuzz/`: four libFuzzer targets - `parse_log`, `push_lines`, `decode_polls`, `settings_file` - seeded
  with `--make-test-log` output and the boundary shapes (a file cut short, a byte order mark half
  arrived). `.github/workflows/fuzz.yml` runs each for a minute daily and on demand; they need a nightly
  toolchain, which is why they are scheduled rather than on every push, and the property tests are what a
  push gets. The first run of these targets found a panic, recorded under Fixed.
* The windowless half of the program - the parser, the settings file, the locale calls and the synthetic
  log generator - is a library target (`src/lib.rs`), because libFuzzer cannot link against a `[[bin]]`.
  The binary still owns the application; none of those modules refer to it.
* `packaging/linux-package.sh`: one `.deb` and one `.tar.gz` from the same staged tree, with the
  dependency list read off `ldd` through the package database rather than typed out, the menu entry
  checked by `desktop-file-validate`, and the icon installed into `hicolor` with the cache refresh that a
  plain file copy needs. The release job installs the resulting `.deb` into an empty `ubuntu:24.04`
  container and with `--no-install-recommends` and opens a window in it, which is the test a hand-written dependency list
   cannot pass - and it found a hole in a machine-derived one too. `winit` opens the X11 and Wayland client
   libraries with `dlopen`, so they are absent from `ldd`, and a package built from `ldd` alone installed
   cleanly into an empty container and then refused to show anything: first
   `libXcursor.so.1: cannot open shared object file`, then `Library libxkbcommon-x11.so could not be
   loaded`. Those nine libraries are now named in `Depends` by measurement, and the container test is what
   keeps the list honest when `winit` changes.
* `packaging/macos-bundle.sh`: a real `.app` bundle - `Info.plist` with the bundle identifier, an
  `LSMinimumSystemVersion` read off the binary instead of guessed, the icon, the licence inside the bundle -
  shipped as a `.zip` and a drag-to-Applications `.dmg`, `plutil -lint` as its test. Unsigned: signing and
  notarising are issue 2, so the first launch is allowed by hand in System Settings.
* Linux AMD64 and ARM64 are built in the release workflow. The runner is pinned to `ubuntu-24.04` by
  number, not `ubuntu-latest`, because a binary linked against a newer glibc than the target ships will
  not start there and the default image moves silently; the ARM64 package is built on a native ARM64
  runner rather than emulated. FreeBSD is not packaged - no runner, no test, so no promise
  (`PORTABILITY.md`).


* `PORTABILITY.md`: which of the eight targets has been **run**, which has only been compiled, where
  the evidence came from, and what a first run on each is likely to show - elevation prompts that have
  never fired, a theme read that only GNOME answers, Courier New substitution, Wayland and high-DPI.
  It ends with the three commands to run and the three things to report, so a report from a platform
  nobody has tested can be acted on.
* CI `portability` job: `cargo check --all-targets --target` for the seven triples no hosted runner
  executes - Windows ARM64, Linux and FreeBSD on AMD64 and ARM64, macOS on Intel - each on a runner
  near enough to the target that the same `cfg` branches are compiled, plus a release build for Windows
  ARM64 whose artefact is uploaded and whose PE header says `0xAA64`.
* `installer/product.wxs`, a WiX v3 per-machine installer: `Program Files\HCW\OSDFollow`, that folder
  added to the machine PATH so `OSDFollow smsts.log` works from a new shell, an advertised Start Menu
  shortcut, an Installed Apps entry with the repository link, and a fixed `UpgradeCode` so a new MSI
  replaces the old version instead of stacking next to it. No `.log` file association, and uninstall
  leaves `%APPDATA%\osdfollow` alone. Builds clean for AMD64 and ARM64 with WiX 3.14 - the toolset a
  hosted Windows runner carries - with `light`'s ICE validation passing; the packaged database says
  `Template=[x64;1033]` and `Template=[Arm64;1033]`, `ALLUSERS=1`, and one environment row writing
  `[INSTALLFOLDER]` into PATH.
* `.github/workflows/release.yml`: builds the distributable files and uploads them as a **draft**
  release on a tag, with a manual dispatch that creates no release at all. Asset names are fixed as
  `OSDFollow-<version>-<os>-<arch>.<ext>`, `SHA256SUMS` is written beside them, and a `tooling` job
  records what a hosted runner can link and whether WiX is installed. No `.app`, `.dmg` or `.deb` yet:
  those want a signing identity (issue 2) and a desktop somebody has actually looked at.

### Changed

* The README no longer says the code "type-checks for" three targets, which is the sort of sentence
  that becomes a "supported platforms" list somewhere else six months later. It points at
  `PORTABILITY.md` and says plainly that nobody has opened a window off Windows.
* Error Lookup now reads a plain number as decimal and only treats `0x` as hex, which is what its own
  label has always said. Before, `70` looked up `0x70`. The original's parse was never measured and its
  binary is no longer available to measure, so `MECHANICS.md` section 11 records this as the rebuild's
  decision and says how to settle it.
* Two tests asserted a four-digit year, which is a machine's locale data rather than a rule: in the
  `C` locale glibc's short date is `12/17/26`. They now assert the shape the rule promises - short
  date, one space, long time, no milliseconds - and pass in any locale.
* The version in the About dialog comes from `CARGO_PKG_VERSION` rather than a number typed into the
  interface, so it cannot drift from the binary being run.
* `Settings::from_bytes` is the one place `settings.json` is parsed, which is what made the corrupt-file
  path testable. Unknown keys are ignored; a known key with the wrong type is refused so the person gets
  defaults rather than half a file.

### Fixed

* **The program did not start on Linux.** The same line would have stopped the first macOS launch too,
  where nobody has run it. `locale::init` asked the C library to take the
  desktop's locale with `libc::setlocale(LC_TIME, b"".as_ptr())`, and `b""` is a zero-length array: no
  storage, so Rust may hand out an aligned dangling address for it, and glibc `strcmp`s whatever pointer
  arrives. Every start died in `setlocale` before a window existed - `locale=0x1` in the core dump, in the
  backtrace under `main`. `c""`, a literal NUL byte in static memory, says the same thing with a pointer
  that exists. No test had caught it because every test in that module calls `date`, `time` or
  `month_names`, which build their own locale strings; the one call `main` makes first was the one call
  nothing made. There is a `cfg(unix)` test for `init` now, and the first Linux run afterwards rendered
  correctly (`PORTABILITY.md`, `shots/linux-xvfb.png`).
* The release build published a debugging file as an installable asset. `light.exe -pdbout=<path>` is not
  the syntax: light reports an unrecognised option as warning LGHT1098 and exits **0**, so the job was
  green while the WiX debugging database landed beside the `.msi` in `dist`, was uploaded, and was listed in
  `SHA256SUMS` next to files a person is meant to install. The space-separated form is used now, and the job
  fails if `dist` holds anything that is not this matrix entry's `.zip` or `.msi` - the same rule that
  caught a loose `OSDFollow.exe` and `LICENSE` a run earlier, so a warning that does not fail a build no
  longer has to be noticed in a log.
* A `time` attribute holding anything non-ASCII stopped the program. The milliseconds were cut out of the
  attribute at a byte count, so `time="1:1:1.1é"` put the cut inside a character, and a byte index inside a
  character is a panic rather than a rejected attribute. Found by the fuzzer within seconds of it existing.
  Such a line now reads as a markup line whose time is not understood, the way every other attribute the
  reader rejects already does.
* One character used to arrive as two `?` when a read boundary fell just after an illegal byte. A block
  containing both an illegal run and the beginning of a character replaced the begun character instead of
  waiting for it, then replaced its continuation bytes when they arrived. It now replaces the illegal run
  and waits for the unfinished character, which is what a lossy read of the same bytes in one go does, and
  is the difference between following a file and opening it.
* A log whose last line never got a newline showed every line but that one. Once a poll finds the file has
  stopped growing, the line it ends on is content and not a fragment: hand written, cut short by a full
  disk, or appended by something that never wrote a newline.
* Following a log that ends in the middle of a character dropped those bytes silently, where opening the
  same file replaced them. The held-back bytes are now settled by the same rule at the end of a file, so a
  log says the same thing whether it was opened or watched.
* A line ending in two carriage returns read differently while following a file than after re-opening it:
  every trailing `CR` was stripped, while `str::lines` - what a re-parse uses - strips the one before the
  newline.
* The stale `app/mechanics.json` lookup is gone; the sheet lives at the top level of the repository.
* A doc comment about the Courier New font, stranded above the window-icon function by the commit that
  added the icon, is back on the function it describes.
* Clippy warnings down from 28 to zero, so CI can deny them.
* Following a Unicode log no longer turns to `?` part-way through. A poll that landed between the two
  bytes of one UTF-16 character, between the two halves of an emoji, or in the middle of a UTF-8 sequence
  used to decode those halves anyway and move the read position past them, which put every later block a
  byte out of step and garbled the rest of the file. The unfinished bytes are now held back and put in
  front of the next read, the way a line that has not finished arriving already was.
* Preferences no longer closes the program when `settings.json` holds a column list shorter than the
  columns - legal JSON, from an older build or a hand edit. The list is completed where the file is read,
  so no reader has to guard itself.
* Saving settings cannot lose them. `settings.json` is written beside itself and renamed over the old
  file, so a full disk or a window closed mid-write leaves either the old settings or the new ones rather
  than a truncated file that reads as no settings at all.
* A release notice only opens a page under this repository's releases. The link comes from the network,
  and a link the program vouches for has to be a link the program recognises.
* `--mechanics-check`, `--make-test-log` and `--screenshot` with nothing after them say what they want and
  exit 2 instead of opening a window; `--lines` with something that is not a number does the same instead
  of quietly meaning 60. A run that takes a screenshot no longer asks GitHub or stamps the settings file.
* Building for Linux and macOS is warning-free: the release-check helpers that only the Windows path calls
  are no longer reported as dead code on a platform that has no network path to call them.
* Typing a `\\server\share\file.log` into Open on Server somewhere that cannot open SMB by itself now
  says that the share has to be mounted first. Before, it passed the path to the operating system and
  reported "no such file or directory", which sends a person to check their spelling.

### Documented

* The Known limits table in `README.md` is no longer a guess: opening a synthetic log headless and sampling
  peak working set from outside measured **~5.9 bytes of RAM per log byte** above the ~250 MB the window
  itself costs (115 MB / 1,000,009 rows → 929 MB and 2.5 s; 201 MB / 1,740,009 rows → 1,439 MB and 3.1 s).
  That is the real meaning of the documented 200 MB limit, and the reason the audit's deferred items - a
  cached filtered-row list, dropping `Entry.raw` - are worth doing the day somebody needs past it.

* `MECHANICS.md` section 1 says why a block read has to hold unfinished characters back, and why a later
  block has to be *told* the file's encoding rather than sniffed again: only a file's opening bytes carry
  a byte order mark.

* `PORTABILITY.md` records that both published `1.0.1` Windows `.msi` files were installed and run by a user -
  AMD64 on a second machine, ARM64 on a Windows on ARM device, reported 2026-12-30 - so the claims that had
  only ever been checked by WiX's ICE rules, a clean database which is not a machine, now have installs behind
  them. Everything else on that table is unchanged and still says so: ARM64 unit tests have not run on that
  hardware, and the macOS bundle has never been mounted.

## 0.1.0 - 2026-12-18

First public import: the reader, the window, the dialogs, the live follow, highlight words, filtering,
find, merging, restart as administrator, the settings file, and `MECHANICS.md` with `mechanics.json`
recording where every rule came from.
