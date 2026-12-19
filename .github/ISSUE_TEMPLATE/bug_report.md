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

* Size on disk, and roughly how many rows: this build's budget is 200 MB and a million rows per tab,
  and past that "slow" is a real answer rather than a bug.
* Format: `<![LOG[ … ]LOG]!>` markup, the older `$$` lines, or plain text.
* Encoding, if you know it. **Do not attach a log with hostnames, site codes, user names or passwords
  in it.** Redact it, or describe the shape instead. If the bug needs the file to reproduce, open an
  issue with the shape and offer to send it privately.

**Machine**

* OS and version (Windows 11 24H2, Ubuntu 24.04, macOS 15 . . .).
* OSDFollow version, from the About dialog, including the edition line.
* How it was started: double-click, command line, from an elevated prompt.
