# Contributing

## Before you start

The point of this program is that its behaviour is *evidence*, not opinion. Every rule in
[MECHANICS.md](MECHANICS.md) comes from reading the shipped commercial tool and cites the string
address or instruction that proves it, and [mechanics.json](mechanics.json) holds the same facts in
machine-readable form. A change to behaviour is a change to a claim, so it needs the same kind of
supporting sentence.

Anything that is *not* evidence belongs in section 11 of `MECHANICS.md` — "Added on request, not in the
original". The two are never mixed, so a reader can always tell what the original did from what this
rebuild chose.

## The commands CI runs

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release -- --mechanics-check
```

`--mechanics-check` runs this program's own rules on fixed inputs and compares the results with
`mechanics.json`. A difference means either the code or the sheet is wrong, and the command names which
rows disagree. It prints how many rows matched, how many are additions this rebuild makes deliberately
and how many differ; only differences fail the build.

There is one command that needs no log file from anyone:

```
cargo run --release -- --make-test-log markup.log --format markup --lines 2000
```

It writes a synthetic log containing the documented edge cases and exits. Use it when you want to try
something on a size or a shape you do not have, and never commit a real ConfigMgr log: those carry
hostnames, site codes and user names.

## Layout

| File | What lives there |
|---|---|
| `src/parser.rs` | reading files: encoding sniffing, the two markup families, the 8192-character line rule, severity |
| `src/settings.rs` | what is on screen and how it is coloured, plus `settings.json` |
| `src/ui.rs` | the window: table, info pane, following, find, highlight, filter |
| `src/dialogs.rs` | every dialog, including Error Lookup |
| `src/elevate.rs` | "Restart as administrator", which is not in the original |
| `src/locale.rs` | date and time formats, dark-mode detection |
| `src/testlog.rs` | the synthetic log generator |
| `src/check*` | `--mechanics-check` itself |

`assets/make-icon.ps1` regenerates the icons from one set of numbers. Only rerun it if the design
changes, and commit the output with the change.

## Pull requests

Keep them small and say what the change is *for*. If a behaviour changed, quote the evidence or say
plainly that this is a new decision of the rebuild and put it in section 11. Tests go next to the code
they test, in the same file, and their names are sentences about behaviour rather than about functions.

The tree is `cargo fmt` clean and clippy-clean at `-D warnings`; both run on every push, so run them
before you push and save yourself a round trip.

A Linux or macOS-only failure is worth seeing before CI tells you about it. With Docker running, one
command reproduces the Linux job, and a named volume keeps the build directory off the shared filesystem
so it is not absurdly slow:

```
docker run --rm -v "$PWD:/work" -w /work -v osdfollow-target:/work/target rust:1.100.1 \
  bash -c "cargo test --target-dir /work/target"
```

This is how the two locale tests in `cargo test` were caught: the container runs the `C` locale, where
glibc's short date is `12/17/26`, and those tests had quietly assumed a four-digit year.

## What not to send

* The commercial binary, its artwork, or strings dumped from it. Citations in `MECHANICS.md` are
  addresses and short quotes for the purpose of documenting behaviour.
* Real logs. Use `--make-test-log`.
