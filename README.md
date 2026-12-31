# OSDFollow

A free, open-source rebuild of **CMTrace**, the Windows log viewer that ships with System Center
Configuration Manager. It reads `<![LOG[ ... ]LOG]!>` markup logs, the older `$$` format and plain
text, following the original's rules for row colours, highlighting, filtering and columns.
Written in Rust with [egui](https://github.com/emilk/egui) / eframe, so it builds outside Windows too.

The current edition is **Angry Young Man**; the About dialog shows the exact version of the build you
are running.

![Light theme](shots/light2.png)
![Dark theme](shots/dark.png)

## Build and run

```
cargo run --release
```

Passing a log on the command line opens it: `OSDFollow --tab <file>`, repeatable for several tabs.

On Windows there are two ways to get it running, and they are for different people. The **zip** is the
one a support tech uses: unpack it anywhere, run `OSDFollow.exe`, nothing is installed and nothing is
left behind. The **MSI** is the one an estate deploys: per-machine, into `Program Files\HCW\OSDFollow`,
with that folder added to the machine PATH so `OSDFollow smsts.log` works from a new command line.
`msiexec /i OSDFollow-1.0.1-windows-x86_64.msi /qn` is the silent form. It does **not** take over `.log`
files - that association belongs to whatever else you open, not to one log format - and uninstalling
removes the program and its PATH entry and leaves `%APPDATA%\osdfollow` (your highlights, filters and
recent files) alone. Both files are unsigned until signing is settled in issue #2, so SmartScreen will
warn on first run.

Off Windows there is one file per shape as well, built the same way CI builds it (`packaging/`). On
Linux: `OSDFollow-<version>-linux-x86_64.deb` (or `-aarch64`), which installs a menu entry and an
icon and takes its dependencies from what the binary actually linked plus the X11 and Wayland
libraries `winit` opens at window time, and `OSDFollow-<version>-linux-<arch>.tar.gz`
for a machine where installing is not wanted - it is a `usr` prefix, so `tar -xzf -C /`. On Apple
Silicon: `OSDFollow-<version>-macos-aarch64.dmg`, drag the app to Applications, or the `.zip` of the same
bundle. No macOS package is signed or notarised, so the first launch is refused and you allow it in
**System Settings → Privacy & Security → Open Anyway**; that is issue #2's certificate, not a bug in the
bundle. Nothing off Windows has been installed on a real desktop by anyone, which
[PORTABILITY.md](PORTABILITY.md) says row by row.

Windows AMD64 is the platform this has been run, compared and measured on, and both Windows `.msi` files have
been installed - AMD64 on a second machine, ARM64 on a Windows on ARM device. The other six targets -
Linux and FreeBSD on AMD64 and ARM64, macOS on Apple Silicon and Intel - compile, and
some of them run their tests in CI. One Linux window has been rendered, in a container with a virtual
screen and software GL ([shots/linux-xvfb.png](shots/linux-xvfb.png)); nobody has seen one on a real
desktop. [PORTABILITY.md](PORTABILITY.md) is the honest table of which claim rests on what, and what a
first run on each is likely to show.

## Where the behaviour comes from

Every rule was read out of the shipped `cm_x64_378880.exe` and is written down with the string
address or the instruction that proves it: [MECHANICS.md](MECHANICS.md). The same facts in machine-readable
form are [mechanics.json](mechanics.json).

```
cargo test
cargo run --release -- --mechanics-check sheet.json
```

`--mechanics-check` measures the running rules against `mechanics.json` and writes the values that
only a person looking at a window can settle; [shots/click-through.md](shots/click-through.md) is such a sheet.
Other flags: `--version` (or `-V`, which prints the version, the edition, the commit and the target it
was built for), `--theme dark|light|system`, `--offline` (no release check for this run, whatever the
preference says - for a comparison where the network traffic itself is what is being looked at),
`--screenshot out.png`, `--dialog <name>`, `--pixels`.

The core job is opening a log someone handed over, so the reader is tested two ways. Property tests run in
`cargo test`: any bytes decoded at any poll boundary say what one read of the same file says, any sequence
of log-shaped fragments reads the same line at a time as a whole file, and any corrupt `settings.json`
leaves a settings file the interface can read. `quickcheck` shrinks a failure to the input that caused it.
Then [fuzz/](fuzz) holds four libFuzzer targets for inputs nobody thought of, which is how a `time`
attribute containing `é` - a panic on a byte index inside a character - turned up. They need a nightly
toolchain, so they run on a daily schedule ([.github/workflows/fuzz.yml](.github/workflows/fuzz.yml))
rather than on every push; one target for a minute locally:

```
mkdir -p fuzz/corpus/parse_log
cargo +nightly fuzz run parse_log fuzz/corpus/parse_log fuzz/seeds -- -max_total_time=60
```

The parser, the settings file, the locale calls and the synthetic log generator are a library target
(`src/lib.rs`) so those targets can reach them; the binary owns the application and nothing in the library
refers to it.

## Making a log to test on

`--make-test-log` writes a synthetic log and exits, so a comparison run, a scale test or a fuzz seed
does not depend on someone sending a real ConfigMgr log full of hostnames and site codes.

```
cargo run --release -- --make-test-log markup.log --format markup --lines 2000
```

`--format markup|legacy|plain|mixed` picks the family of lines, `--lines` how many generated entries
on top of the fixed edge cases, and `--utf16` writes UTF-16LE with a byte order mark, which is the
other shape the reader has to sniff. The edge cases are the documented ones: a line capped at 8192
characters, an entry spanning two lines, an entry with no attributes, `fail` without `failover`, a
legacy line with too few groups, and a line holding only the closing marker.
`src/testlog.rs` feeds its own output back through the parser in a test, so the generator cannot
drift away from what this program actually reads.

## Known limits

Nothing in the original is measured against file size, so this is this rebuild's own budget, stated
so a surprise is a bug report and not a mystery:

| Limit | Value | What happens past it |
|---|---|---|
| File size followed | **200 MB** | it still opens and follows, but slowly: every row is held in memory and the list is rebuilt on repaint |
| Rows in one tab | **1,000,000** | same as above; memory grows with the row count and nothing is paged to disk |
| One line | 8192 characters | cut to 8192 with the last three characters as dots, which is what the original does |
| Tabs | as many as you can afford | each tab holds its own rows |

The first two rows are measured rather than guessed. `--make-test-log` output in `mixed` format was opened
headless with `--tab <log> --screenshot`, which exits after six frames, so what is timed is open plus first
paint; peak working set was sampled from outside the process. One Windows AMD64 machine, warm shader cache,
`release` build at `a27b65b`:

| Log | Rows | Open + first paint | Peak working set |
|---|---|---|---|
| 2 KB | 20 | 1.2 s | 254 MB |
| 11.5 MB | 100,009 | 1.4 s | 378 MB |
| 115 MB | 1,000,009 | 2.5 s | 929 MB |
| 201 MB | 1,740,009 | 3.1 s | 1,439 MB |

Time is nearly flat because the parse is one pass and the row list is virtualised. Memory is not: the slope
is the number worth planning with, about **5.9 bytes of RAM per log byte** above the ~250 MB the window costs
before any log is open. That is what the 200 MB row means in practice - roughly 1.4 GB for the file alone,
before anything else on the machine asks for room.

A real `smsts.log` is not synthetic `mixed` output, so translate with the bytes-per-byte slope rather than
the row counts: line density, not row count, is what drives the memory here.

If a log you actually work with, at the size you actually work with, is slow or runs out of memory,
**open an issue** and say the file size, the row count and what the machine has. The table above is one
machine and one synthetic generator; your logs are the other half of the evidence.

## This rebuild's own additions

Not evidence about CMTrace, listed so the two are not confused (section 11 of MECHANICS.md):

- **Restart as admin** at the end of the toolbar: UAC on Windows, `sudo` in a terminal emulator on
  Linux/\*BSD, `osascript` on macOS. The new copy reopens the same tabs.
- **Theme modes**: `Tools > Theme > Dark / Light / Follow OS`, also on Preferences > General.
  Default `Light`, the classic palette the original draws in. Warning and error rows keep the
  original's hard-coded colours in every theme.

Section 10 of MECHANICS.md covers the deliberate differences: settings in a JSON file rather than
the registry, Date/Time taken from the running system, and a Time filter that accepts a bare
`HH:MM:SS` as a time of day.

## Origin

The brief was: recreate Microsoft's CMTrace as a free open-source program in Rust, portable in the
end to Linux and macOS and possibly the BSDs. The rules came from the shipped binary; the working
notes from that pass are under [research/](research/), which also says what was deliberately left
out of the repository and why.

CMTrace is a Microsoft product. This project is not affiliated with or endorsed by Microsoft and
ships no Microsoft code and no Microsoft binary.

## Repository

<https://github.com/haplopeart/OSDFollow> — source, issues, and releases.

## Asking about new versions

Off until you turn it on: **Preferences → New versions**. Nothing is fetched and nothing is
installed by itself.

When it is on, once a day the program makes one HTTPS `GET` of
`api.github.com/repos/haplopeart/OSDFollow/releases/latest` with a user-agent of its own version, and
if the newest release is ahead of the build you are running it says so in the status bar and in the
About dialog. Clicking opens the release page. That is all: no install identifier, no machine name, no
user name, no log content, no paths, and no download. Requests use the operating system's own HTTP
stack, so the machine's proxy and certificate configuration is respected rather than overridden.

The check runs on Windows only, because that is where the system HTTP stack is; on Linux and macOS the
program never asks and never says anything about versions. Adding a TLS library to a log viewer so it
can phone home on those platforms is not a trade most people running it would want to make for them.

Self-update is deliberately not implemented. An update that fires a consent dialog by itself, on a tool
whose users run it as administrator on a deployment machine, looks exactly like malware; and there is
nothing to verify a download with until release assets are signed and checksummed (issue #2), or to
decide who owns the installed files until the installer exists (issue #5).

## Support this project

OSDFollow is free and open source, and it stays that way. If it saves you time on a call, that helps
keep it moving:

- Patreon: <https://patreon.com/haplopeart>
- Buy Me a Coffee: <https://buymeacoffee.com/haplopeart>

Sponsorship buys you nothing extra: no features, no priority, no telemetry. It is listed in the
About dialog because someone who uses this at 2am on a broken deployment machine might want it to
exist next year.

## License

MIT — see [LICENSE](LICENSE).
