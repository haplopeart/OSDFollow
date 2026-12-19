---
name: Bug report
about: Something this reader does that it should not
labels: bug
---

**What you did**

The log, the click, the command line. Enough that someone else can do the same thing.

**What you expected**

What the original tool does here, if you know, and why you think so. If you have checked
`MECHANICS.md` and the rule there disagrees with what this build does, quote the row: that is the
strongest report you can file.

**What happened instead**

The text on screen, or a screenshot. If it crashed, the terminal output.

**The log**

* **Its first line**, with anything identifying in it redacted. The first line is what decides the
  format of the whole file (the reader picks markup, legacy or plain from it and never changes its
  mind), so a report without it usually cannot be reproduced.
* Size on disk, and roughly how many rows: this build's budget is 200 MB and a million rows per tab,
  and past that "slow" is a real answer rather than a bug.
* Encoding, if you know it. **Do not attach a log with hostnames, site codes, user names or passwords
  in it.** Redact it, or describe the shape instead. If the bug needs the file to reproduce, open an
  issue with the shape and offer to send it privately.

**Machine**

* OS and version (Windows 11 24H2, Ubuntu 24.04, macOS 15 . . .).
* The whole line from `OSDFollow --version`, which carries the version, the edition, the commit and
  the platform. The About dialog shows the same commit and platform under the version, if the program
  still starts.
* How it was started: double-click, command line, from an elevated prompt.
