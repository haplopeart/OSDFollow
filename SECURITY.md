# Security Policy

## What this program is

OSDFollow reads log files and draws them. It has no server, no accounts, no telemetry, and it makes
no network requests of its own: the only outbound traffic is when a person clicks a link in the About
dialog, or when the update check is enabled and allowed to fetch one release listing.

## Reporting a vulnerability

Use [GitHub private security advisories](https://github.com/haplopeart/OSDFollow/security/advisories/new).
That keeps the report out of the open issue tracker while it is still exploitable.

You should get a reply within a week. If the report is valid, a fixed build is published and the
advisory is made public with the credit you ask for.

## What counts

A file that should not crash the reader is a bug, not a vulnerability: log files are untrusted input by
nature, because the program is pointed at whatever a failed deployment left behind. A crafted log that
panics, escapes the reader's size limits, or makes the program read outside the file is in scope.

Also in scope: path traversal in the log-directory feature, a follow reader that writes outside the log
file, an elevation path that runs something other than this program, and anything that lets a log file
run code.

## What does not count

* A log file being slow or large. The size budget is written down in the README; past it the program is
  slow, which is a performance bug to file as an ordinary issue, not a security report.
* A machine that is already compromised. Reading a log assumes the disk is honest.
* The synthetic log generator (`--make-test-log`), which only ever writes the file you name.
* Anything about the original commercial tool this rebuild imitates. Nothing from that binary ships
  here, and this repository makes no claim about it.
