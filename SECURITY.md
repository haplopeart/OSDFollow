# Security Policy

## What this program is

OSDFollow reads log files and draws them. It has no server, no accounts, no telemetry. By default it
makes no network requests at all.

One request exists, and only if a person turns it on in **Preferences → New versions**: once a day, one
HTTPS `GET` of this repository's `releases/latest` on GitHub, with a user-agent carrying the program's
own version, to say "a newer version exists". Nothing else leaves the machine - no install identifier,
no host name, no user name, no paths, no log content - and nothing is ever downloaded or run. It is
implemented on Windows through the operating system's own HTTP stack, so proxy and certificate policy
is the system's, and it does not exist at all elsewhere. The rest of the time the only outbound traffic
is a link someone clicks in the About dialog.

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
