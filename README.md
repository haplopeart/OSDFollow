# OSDFollow

A free, open-source rebuild of **CMTrace**, the Windows log viewer that ships with System Center
Configuration Manager. It reads `<![LOG[ ... ]LOG]!>` markup logs, the older `$$` format and plain
text, following the original's rules for row colours, highlighting, filtering and columns.
Written in Rust with [egui](https://github.com/emilk/egui) / eframe, so it builds outside Windows too.

![Light theme](shots/light2.png)
![Dark theme](shots/dark.png)

## Build and run

```
cargo run --release
```

Passing a log on the command line opens it: `OSDFollow --tab <file>`, repeatable for several tabs.

Windows is the platform this has been run and compared on. The code type-checks for
`x86_64-unknown-linux-gnu`, `x86_64-unknown-freebsd` and `aarch64-apple-darwin`, but the
non-Windows paths (sudo in a terminal emulator, the macOS password dialog) have never been run.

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
Other flags: `--theme dark|light|system`, `--screenshot out.png`, `--dialog <name>`, `--pixels`.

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

## License

MIT — see [LICENSE](LICENSE).
