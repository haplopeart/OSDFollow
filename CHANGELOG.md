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
  and issues #2 and #5 for why not yet.
* `SECURITY.md`, `CONTRIBUTING.md`, `.gitattributes`, a bug report template and `.github/FUNDING.yml`.

### Changed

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

* The stale `app/mechanics.json` lookup is gone; the sheet lives at the top level of the repository.
* A doc comment about the Courier New font, stranded above the window-icon function by the commit that
  added the icon, is back on the function it describes.
* Clippy warnings down from 28 to zero, so CI can deny them.

## 0.1.0 - 2026-12-18

First public import: the reader, the window, the dialogs, the live follow, highlight words, filtering,
find, merging, restart as administrator, the settings file, and `MECHANICS.md` with `mechanics.json`
recording where every rule came from.
