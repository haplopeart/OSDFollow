# CMTrace - verified mechanics

The rebuild is called **OSDFollow** (named by the person); everything numbered below is the
shipped Microsoft program, read out with Craft Anything (Ghidra through REA). Sections 10 and
12 say where the rebuild is deliberately not identical, and section 11 is the one thing it
adds on request, which the original never had.

Every rule below was read out of the shipped program with Craft Anything (Ghidra through
REA). Nothing here is a guess: each line cites the string address or the instruction that
proves it. Where the rebuild cannot be identical to the original, the difference is stated.

On 2026-12-19 a fresh Craft Anything session (Ghidra 12.1.4, same payload sha256) independently
re-opened the program and re-read the parser (`sub_1400028ec`, `sub_1400022bc`), the dispatcher
(`sub_140002ea4`), the highlight engine and its thread-number derivation (`sub_140003018`,
`sub_1400035ec`, `sub_140003738`) and the reader's format-detection state machine
(`sub_140005878`), and re-found every cited string and settings address. All of it agreed with
this document and with the code — 0 discrepancies — and the rebuild re-measured green
(`--mechanics-check` exit 0, 92 match, 0 differ; investigation finding `fnd_34`).

**Target:** `cm_x64_378880.exe` — sha256
`a92ab2881b38027758aa5c2d7f1994309a03e009f4c7cd62abb6ac4f9768e52b`, image base
`0x140000000`, 64-bit, the program `CMTrace.exe` extracts and runs. `C:\Windows\System32\CMTrace.exe`
itself is only a loader, read off the copy on this machine on 2026-12-18: version
`5.00.9128.1007`, `InternalName CMTraceLoader.exe`, sha256
`6bfcbaaf0a9b936451bde4785972a7610c1e66b808d97d190c59e7424e90a623`, holding a 32-bit payload at
file offset `0x126d0` and the 64-bit one at `0x67098`. That second payload is the build this
document describes — its `.rdata` puts `<![LOG[` at `0x1400359d0`, `]LOG]!>` at `0x140035a20`,
`$$<%lu` at `0x14003592c`, the two attribute templates at `0x140035200` and `0x140035300` and
`failover` at `0x1400351b8`, exactly as cited below, and it imports `GetLocaleInfoW`. Function
names are Ghidra's (`sub_…` / `FUN_…`); the address in brackets is the instruction inside it.

Machine-readable copy of the numbers: [`mechanics.json`](mechanics.json).

---

## 1. The three line formats, chosen once per file

`sub_140005878` is the reader. It calls `ReadFile` with `0x10000` (64 KB) per turn, sniffs
the BOM on the first block — UTF-16 on the `FF FE` marker (`LAB_140005cef`, which skips 2
bytes and sets the per-file state to `3`) or when the 2nd and 4th bytes are zero, and UTF-8 for
`EF BB BF` (`LAB_140005d54`, which skips 3 and sets the code page to `0xfde9`, `CP_UTF8`) — and
keeps a per-file format byte. The format is decided by the first line and a file does not
switch half way through:

| Format | Decided by (while the per-file state `+0x10a == -1`) | Evidence |
|---|---|---|
| Markup | `strncmp(line, "<![LOG[", 7) == 0` → state `2` | `FUN_140005878`: narrow `<![LOG[` at `0x1400359c8`, compared at `0x140005f03` (the wide copy at `0x1400359d0` is what the parser uses) |
| Legacy | the line **contains** the narrow marker `$$<` (`FUN_140012474`, not a scanf template) → state `0` | `DAT_14003592c` = `24 24 3C 00`, searched in `FUN_140005878` |
| Plain | neither → state `1`, and this **does** set the state, locking the file: the reader tests again only while the state is `-1` | `FUN_140005878` detect branch; merging a state-1 (plain) file raises "The file %s is not in a supported format for merging." |

**Corrected by this decompilation pass** (`FUN_140005878` read 2026-12-18 from the payload whose
sha256 is the one cited above, and confirmed against the dispatcher `sub_140002ea4`, where format
`0` is the legacy parser and `1` the plain branch). The format is fixed by the file's **first
line**, not by the first recognised line: detection runs only while the per-file state `+0x10a` is
`-1`, and on that first line it sets `2` (markup), `0` (legacy) or `1` (plain) — never leaving it
`-1`. So a file whose first line is neither markup nor legacy is locked to **plain**, and every
later `<![LOG[` line goes to the plain branch and is shown verbatim (coloured only by the plain
keyword rule), not parsed as markup. Legacy detection is a plain substring search for `$$<`
(`FUN_140012474(_Str1, &DAT_14003592c)`), not a `$$<%lu` `swscanf`; an earlier pass of this
document had both the state numbers (legacy is `0`, not `1`) and that template wrong. The rebuild
now matches: `LineAccumulator::push` fixes `Format::detect(first_line)` once, plain included.

Second, the `0x2000`-character truncation (appending `...`) and the non-printable→`.`
substitution happen on the plain and legacy lines too (the narrow paths at `LAB_1400061dc` and
`code_r0x000140006064`), not only in `state == 3`; the rebuild reproduces neither. A ConfigMgr
log line is never 8192 characters and the substitution is cosmetic, so this stays a stated
omission, not a silent gap.

The reader reads a block at a time (`0x10000`), and so does following a file that someone is still
writing. A block boundary can fall between the two bytes of one UTF-16 character, between the two
halves of a character written as a surrogate pair (an emoji), or in the middle of a UTF-8 sequence.
Consuming those bytes anyway is what a naive block read does, and it does not merely lose a
character: the read position moves ahead of the characters, so every later block of a UTF-16 log is
one byte out of step and says `?` for the rest of the file. The rebuild holds the unfinished bytes
back and puts them in front of the next block, which is the same thing it already does for a line
that has not finished arriving. No citation is offered for what the original does here: the behaviour
only shows on a live file, and a binary in a folder cannot be asked. What is cited above - the BOM
decided once, kept per file - is the part the rebuild is bound by, and it is why the later blocks
have to be *told* the encoding rather than sniffed again: only a file's opening bytes carry a mark.

`sub_140002ea4` is the dispatcher, keyed on the format number the reader chose: format `2` goes to
`sub_1400028ec`, format `0` to `sub_1400022bc`, anything else stores the line verbatim (cut to
`0x2000` characters) and colours it by keyword only. A plain entry is allocated with **no
timestamp** (`entry+0x40 = 0`) and **zone `-1`** (`entry+0x54`) — that is what the empty Date/Time
cell (section 6) and the always-passing Time filter (section 7) key off.

## 2. Markup entries — `sub_1400028ec`

A markup entry is `<![LOG[` + message + `]LOG]!>` + ` <time="…" date="…" …>`.

| Rule | Proof |
|---|---|
| The text must **start** with `<![LOG[`, not merely contain it | `0x1400359d0` compared at the start of the line |
| The message ends at the **first** `]LOG]!>` | `0x140035a20`, `wcsstr` at `0x140002b0f` |
| A message with no line break inside is stored as it stands | `0x140002b1f` (`local_358 != -1` test) |
| Joined multi-line messages use **CRLF** | `mov dword ptr [rsi], 0xa000d` at `0x140002b41` — `0d 0a` little-endian |
| Attributes are applied only when the text after the closer contains `" type="` (a quote glued to `type=`) | `0x1400351d0`, tested at `0x140002c07` |
| Without it the marker text is thrown away and the **whole raw line** becomes the entry | the fall-through at `0x140002c07` |
| Two `swscanf` templates. `0x140035200` = `<time="%02u:%02u:%02u.%03u%d" date="%02u-%02u-%04u" component="%100[^"]" context="" type="%u" thread="%u" file="%100[^"]"` is the default; `0x140035300` is the same but `context="%*[^"]"` (captures and discards a non-empty context). The one used is decided by whether the wide char before `" type="` is a quote (`0x22`) | `FUN_1400028ec`: default `0x140035200`, switched at `*(short*)(lVar9-2) != 0x22` |
| Flags (`entry+0x58`) start at **4** = "has attributes" | `mov [rbx+0x58], r14d` at `0x140002deb` |
| `type="2"` → flags `0x14` (attributes + warning bit `0x10`) | `sub eax, 2` at `0x140002df2`, `mov eax, 0x14` at `0x140002e03`, stored at `0x140002e0b` |
| `type="3"` → flags `0xc` (attributes + error bit 8) | `mov eax, 0xc` at `0x140002dfc` (the `cmp eax, 1` at `0x140002df7` is what makes it type **3**) |
| Any other `type`, including `1`, keeps the base `4` | `jne 0x140002e0e` at `0x140002dfa` |
| Error bit 8 is also set when the lower-cased **first 99 characters** of the message contain `fail` **and not** `failover` | `0x1400351a8` / `0x1400351b8` loaded at `0x1400029dd` / `0x1400029f3`; `or r14d, 8` at `0x140002e14`, stored at `0x140002e18` |
| `error` and `warn` are **never** tested in this parser | no reference to `0x140035078` / `0x1400350b0` from `sub_1400028ec` |

So a `type="1"` line that only mentions an error stays black, and a `type="2"` line that
says "failed" turns red. `parser.rs`: `parse_markup`, `mentions_fail`.

Entry fields, read off the Ghidra body of `FUN_1400028ec` (evidence
`ev_cc54ab241d399a7389e97ebaa1395dae288851abe7d94e7bbb67a26c8a69b357`):

| Offset | Contents | Proof (instruction) |
|---|---|---|
| `+0x00` | the **message** text (between the markers, a `std::wstring`) | `FUN_140009154(param_4, pwVar16, n)` at the closer |
| `+0x20` | the `file=` attribute (`std::wstring`) | `lea rcx,[rbx+0x20]` and `call sub_140009154` at `0x140002de6` |
| `+0x40` | FILETIME | `lea rdx,[rbx+0x40]` at `0x140002dad`, `SystemTimeToFileTime` called at `0x140002db5` |
| `+0x48` | the **component** string, interned — the first `%100[^"]` capture, matched against a `std::vector` or freshly allocated and pushed | the interning loop, then `*(param_4 + 0x48) = psVar3` |
| `+0x50` | thread id — the value the Thread filter row and both highlight thread boxes compare | `mov [rbx+0x50], eax` at `0x140002dbe` |
| `+0x54` | the zone tail off `time="…+060"` (a signed `%d`); stored, never formatted | `mov [rbx+0x54], eax` at `0x140002dc4` |
| `+0x58` | flags: `1` multi-line, `2` highlighted, `4` has attributes, `8` error, `0x10` warning | `mov [rbx+0x58], …` at `0x140002deb`, `0x140002e0b`, `0x140002e18` |

Correction from this pass: `+0x48` is the **component**, not the message. The message text
lives at `+0x00` and the `file=` attribute at `+0x20`. The old-format parser `FUN_1400022bc`
(evidence `ev_961a193f11cf88f333e3939a14299f1b0c26da75e5d2950a89d2810bf31ffd3e`) fills the
same fields — interned component at `+0x48`, thread at `+0x50` via
`swscanf … "thread=%lu (0x%lX)"`.


The zone is stored and never printed (section 6).

## 3. Old-format entries — `sub_1400022bc`

An old line is a message followed by a tail of `<…>` groups after `$$`, for example
`Copying the file.$$<$ZTIGather><$12-17-2026 09:15:12.001+06000><$thread=6580 (0x19B4)>`.

| Rule | Proof |
|---|---|
| A leading `~` is dropped, and only when the line has three or more `<…>` groups | `cmp ebx, 3` at `0x1400023c9`, `cmp word ptr [r14], 0x7e` at `0x1400023da` |
| Trailing spaces and `~` are trimmed by **one loop**, so `text~ ` loses both | the loop `0x1400023f9`–`0x140002413`: `cmp [rax], cx` (space) then `cmp word ptr [rax], 0x7e` |
| The **last** `$$<` in the line is the one that counts | `$$<` at `0x1400359a8` (2 references), scanned at `0x14000233f` and `0x14000235e` |
| Groups are `<` … `>` pairs; a `<` or `>` cut short by `\r`/`\n` ends the count | the `wcspbrk` scan, `0x14000238b` |
| More than two groups is what sets the "has attributes" bit 4 | `or dword ptr [rdi+0x58], 4` at `0x1400023d6` |
| With no attributes the line is kept whole and coloured by keyword only | `test byte ptr [rdi+0x58], 4` at `0x1400023e5` |
| **Without** attributes the whole trimmed line is the Log Text; **with** attributes it stops at the `$$`, so the `<$…>` tail is never shown. Cut to 0x2000 characters | `test byte ptr [rdi+0x58], 4` / `if ((flags & 4) == 0) text = line + length` at `0x1400023e5`; `call sub_140009154` at `0x140002438` with `mov r15d, 0x2000` / `cmovb` at `0x140002420`–`0x14000242c` |
| Group values start **two characters past** `<` (the format writes `<$`) | `mov edx, 0x3c` at `0x1400024d5`, then `+ 2` |
| Timestamp template `%02hu-%02hu-%04hu %02hu:%02hu:%02hu.%03hu%05ld`, tried only when the group is ≥ 21 characters with `-` at index 2 **and** 5 | `0x1400350c0`, used at `0x1400026ae`; the two `-` tests are at `0x140002662` and `0x140002669` |
| Any other shape goes to the second branch, `%s %s %hu %hu:%hu:%hu.%hu %hu %[a-zA-Z ]`, whose month name is looked up by an FNV-1a hash (`0xcbf29ce484222325` × `0x100000001b3`) | `0x140035120`, used at `0x14000270d`; the hash constant is at `0x140002772`; the field order is the vararg order at `0x1400026ff`-`0x140002709`, written out in `parser.rs::legacy_timestamp_named` |
| Thread template `thread=%lu (0x%lX)` | `0x140035178`, used at `0x140002886` |

The keyword test runs on a copy of that trimmed line and only when two helpers pass
(`sub_14001f08c` at `0x14000244b`, `sub_14001d86c` at `0x14000245b`); it starts at `0x140002464`.

### Keyword colours

The two non-markup paths read the same words but in a different order, so one corner of
behaviour differs. Both lower-case the line first.

**Old format** — `sub_1400022bc` at `0x140002464`–`0x1400024a3`, on the trimmed message:

1. `error` (`0x140035078`) → error bit `0x8`
2. else `fail` (`0x140035088`) and **not** `failover` (`0x140035098`) → error bit `0x8`
3. else `warn` (`0x1400350b0`) → warning bit `0x10` — reached even when the line says
   `failover`, so `fail` + `failover` + `warn` ends up **yellow**

Rebuild: `parser.rs` `keyword_severity`. A line mentioning only a failover is not coloured.

**Plain (unrecognised) file** — the dispatcher `sub_140002ea4` at `0x140002f45`–`0x140002f87`:

1. `error` (`0x1400351e8`) → error bit `0x8`
2. else `fail` (`0x140035400`): if the line also contains `failover` (`0x140035410`) it
   **jumps to the end with no colour at all** and never looks at `warn`; otherwise error
3. only with no `fail`: `warn` (`0x140035428`) → warning bit `0x10`

Rebuild: `parser.rs` `plain_severity` (separate from `keyword_severity` for exactly this
reason). The single input they disagree on is a plain line holding `fail`, `failover` **and**
`warn` with no `error`: uncoloured in the original, and now uncoloured in the rebuild.

## 4. Row colours — `sub_140004ad8`

`NM_CUSTOMDRAW`, decided in this order (flags read as `pWVar3[0x2c]`, i.e. `entry+0x58`):

| Row state | Text | Background | Proof |
|---|---|---|---|
| Selected (item-state bit 1) | `GetSysColor(14)` while the list has focus, `GetSysColor(18)` when it does not | `GetSysColor(13)` focused, `GetSysColor(15)` unfocused | `GetFocus` `0x140004b8e`; background `lea ecx,[rbx*2+0xd]` + call `0x140004bb4`; text index `lea ecx,[rbx*4+0xe]` at `0x140004bba` |
| Highlighted (bit 2) | `GetSysColor(8)` | `*(DWORD*)(settings+0x320)` | `mov r14d,[r13+0x320]` `0x140004bc9`, `mov ecx,8` `0x140004bd0` |
| Error (bit 8) | `0x0000FFFF` yellow | `0x000000FF` red | `mov eax,0xffff` `0x140004bdd`, `mov r14d,0xff` `0x140004be2` |
| Warning (bit 0x10) | `GetSysColor(8)` black | `0x00FFFF` yellow | `mov ecx,8` `0x140004bf0`, `mov r14d,0xffff` `0x140004bf5` |
| Anything else | `GetSysColor(8)` black | `GetSysColor(5)` white | `GetSysColor(5)` at `0x140004c02`, `mov ecx,8` at `0x140004c08` |

Corrected this pass from the machine code. The colour block is `0x140004b9e`–`0x140004c10` (not
`0x140004dc0`–`0x140004e18`, which lies in the column-drawing code), and `SetTextColor` at
`0x140004c1b` / `SetBkColor` at `0x140004c27` fix which value is which: `eax` is the **text** and
`r14d` the **background**. `GetSysColor(5)` is `COLOR_WINDOW` (white) and `GetSysColor(8)` is
`COLOR_WINDOWTEXT` (black), so an ordinary row is black on white and a warning row black on yellow;
the earlier note had the last two rows' indices swapped. The tests run in the order
selected → highlighted → error → warning → normal and the first match wins.

The highlight background defaults to `FFFF00` (`0x140035a50`, written by `sub_140006974`
at `0x1400069a1`). `settings.rs`: `row_colors`.

## 5. Highlighting — `sub_140003018`

* One word, kept at `settings+0x88`. Empty → no text test at all.
* **Case-insensitive unless** `settings+0x128` is set: when it is 0 the word and the entry
  text are both copied and run through `_wcsupr` (`0x140003060`–`0x1400030d0`).
* The word is matched against the **Log Text only** — `param_2` is the entry's text string;
  the Component column is not searched.
* Then, only when the text did **not** match, the entry's **thread** is compared with two ids
  `sub_140003738` derives from the same word (`sub_1400035ec` at `0x1400035ec`): the word read
  as a **decimal** number (stored `settings+0x400`) and as a **hexadecimal** one (`+0x404`).
  The decimal reading survives only while the word stays pure decimal (no `0x` prefix, no
  `a`-`f`); a hex letter or the prefix zeroes it (`0x140003738`), leaving only the hex id. So
  typing a thread's number in the Highlight box colours that whole thread; a stored `0` never
  matches.
* The outcome is flag bit 2 on the entry, set or cleared (`0x140003120`), which section 4
  then paints.

Rebuild: `settings.rs` `matches_highlight` tests every word the user added against the Log
Text with the same case rule, and — when the text misses — compares the row's `thread` with the
word's decimal and hex readings exactly as `sub_1400035ec`/`sub_140003738` produce them.

## 6. Columns and formats


| Column | Format | Proof |
|---|---|---|
| Log Text, Component | the stored strings | `sub_140004ad8` draws them |
| Date/Time | `GetDateFormatW(LOCALE_USER_DEFAULT, 1)` — flag **1 = `DATE_SHORTDATE`** (`DATE_LONGDATE` is 2) — then a space (`0x140035434`), then `GetTimeFormatW(LOCALE_USER_DEFAULT, 0)` = the locale's long time; **no milliseconds, no zone** | flag from `lea edx,[r14-0x27]` (`r14d = 0x28`, set at `0x140004f39`) at `0x140004f5d`, call at `0x140004f61`; the space is appended by `sub_140001640` at `0x140004f75`; time call at `0x140004f9e` |
| Date/Time with no timestamp | an **empty** cell | `cmp [rcx], r14` / `je` at `0x140004f2a`, before `FileTimeToSystemTime` |
| Date/Time, as copied | the **invariant** locale instead: `GetDateFormatW(0x400, 1)`, space, `GetTimeFormatW(0x400, 0)` | `0x140003ccf`, `0x1400351b4` appended at `0x140003ce6`, `0x140003d2c` — see section 13 |
| Thread | `%lu (0x%lX)` | `0x1400355e0` at `0x140004f05` (also the info pane: `0x140035608` at `0x140005738`) |
| Thread, printed | `%-4lu (0x%04lX)` | `0x140035478` at `0x1400039ff` |
| Column order | Log Text, Component, Date/Time, Thread | header string `0x14005f7d6` (tab separated), draw loop in `sub_140004ad8` |
| Printed widths | Component 30, Date/Time 22, Thread 14 characters (Log Text takes the rest), padded with `%-*ws` and separated by `" \| "` | widths array `0x1400359b0`, separator `0x140035440`, template `0x140035450`, used by `sub_1400038d8` at `0x14000394b` |
| Font | `Courier New` (the list selects the font held at `settings+0x70`; the print path creates 10 pt, weight 400, fixed pitch: `MulDiv(10, LOGPIXELSY, 72)`) | `0x1400356f8`, `CreateFontW` at `0x140006c10` |

Corrected again this pass, from the stored disassembly rather than a note: `lea edx,[r14-0x27]`
with `r14d = 0x28` gives **1**, and `DATE_SHORTDATE` is 1 while `DATE_LONGDATE` is 2, so the
original shows the **short** date and the long time of the *user's* locale — `12/17/2026
9:15:12 AM` on an en-US machine, `17/12/2026 09:15:12` on a French one. An earlier pass of this
file called flag 1 the long date; that was wrong, and it had left the rebuild showing a
hard-coded `MM-DD-YYYY HH:MM:SS`.

The rebuild now asks the running system, the way the original asks Windows: `locale.rs` calls
`GetDateFormatW(LOCALE_USER_DEFAULT, DATE_SHORTDATE, …)` and `GetTimeFormatW(… , 0, …)` on
Windows, and the C library's `%x` / `%X` (the local short date and long time, after
`setlocale(LC_TIME, "")`) on Linux, macOS and the BSDs, joined by the same single space. Neither
milliseconds nor the zone tail are shown, an entry with no timestamp still gets an empty cell,
and the timestamp is kept to the millisecond internally for sorting, merging and the Time filter.
The only case left to the fixed fallback shape is a system that refuses to format the date.

**Measured on the screen, 2026-12-18** (first reference picture of the running original,
`checks/original/cmtrace_sample.png` and its UI tree `cmtrace_sample.json`). In a 1376 x 729
window the list is 1356 px wide and its four columns are **981 / 134 / 104 / 64** px, in the order
Log Text, Component, Date/Time, Thread; the header is 24 px tall and every row **19** px, in
Courier New 10 pt, with no gridlines. The last column ends at the window's right edge, and the
row colour fills the row to that edge. The rebuild keeps that ratio - Log Text taking the slack,
19 px rows, 24 px header - while the three narrow columns are as wide as its own drawing of the
same text needs, since egui's Courier runs a little larger than GDI's at the same nominal size.
The window title is `<program name> - [<full path of the log>]`; ours puts its own name in front,
for the reason in section 10, and follows the active tab.

## 7. Filtering — `sub_140003144`

Settings layout of the four rows, from the Ghidra body of `sub_140003144` (evidence
`ev_33af3d35d20f436ba84573e185d7d15c60755e0aa066f6d341b02e871f7aac35`):

| Row | Clause at | Value at | Compared against | Meaning of the numbers |
|---|---|---|---|---|
| Log Text | `+0x190` | `+0x198` | entry `+0x00` (the message) | 1 contains, 2 does not contain, 3 is equal to, 4 is not equal to |
| Component | `+0x238` | `+0x240` | entry `+0x48` (the component) | same four |
| Thread | `+0x2e0` | `+0x2e8` | entry `+0x50` | 3 is equal to, **any other number** is not equal to, compared as a number |
| Time | `+0x2f0` | `+0x2f8` | entry `+0x40` | 3 equal, 4 not equal, 5 entry is before, 6 entry is after, comparing FILETIMEs |

Each text row filters its **own** column: the Log Text row reads the message (`param_2[0]`)
and the Component row reads the component (`param_2[9]`), so the rebuild's `entry_passes`
(text on `entry.text`, component on `entry.component`) matches. *(Correction from this pass:
the Log Text row is at `+0x190` / `+0x198`, not `+0x1a0` / `+0x1a8`.)*

* Both sides of a text comparison are copied and run through `_wcsupr`
  (`0x140003231`, `0x140003340`) — **the filter is always case-insensitive**; the Highlight
  dialog's case flag is never read here.
* The Time row compares whole timestamps (`entry+0x40 - filter`), not the time of day, and
  **an entry with no timestamp passes** instead of being hidden (`0x140003180`).
* A clause number outside the row's table skips that row (`goto LAB_140003336`), so the
  entry is not filtered out by it.
* Every enabled row must pass: any failing row jumps to the reject label
  (`LAB_140003465`), which sets entry flag bit 1 — "filtered out".

`settings.rs`: `entry_passes` with `text_ok`, `thread_ok`, `time_ok`; the per-row dropdown
lists are `TEXT_CLAUSES`, `THREAD_CLAUSES`, `TIME_CLAUSES` (`dialogs.rs`).

## 8. Status bar and messages

| Text | Address |
|---|---|
| `Merged:` (window/tab prefix) | `0x140035978` |
| `&Update Interval` → `Check for new lines every` [edit] `milliseconds` | `0x14005e812`, `0x14005e84e`, `0x14005e8b6` |
| `Date/Time:` (info pane label) | `0x14005efdc` |
| `Elapsed time is %luh %lum %lus %lums (%lu.%03lu seconds)` | `0x14005fa9e` |
| `The update interval cannot be less than 500 milliseconds` | `0x14005fc20` block |
| `Cannot compare entries with that do not have a timestamp` | same block |
| `The file %s is not in a supported format for merging.` + `Click OK to continue without it or Cancel to abort.` | `0x140035710` (three identical copies: `0x140035620`, `0x140035710`, `0x1400357f0`) |
| `Check for new lines every` (Preferences label) | `0x14005e84e` |
| `Save selected lines only` / `Ignore existing lines` | `0x14005dd02` / `0x14005e49c` |

**Correction from a second look.** `lines loaded` (`0x14005edac`) is not status-bar text. In
`.rsrc` it follows `&Refresh Interval` (`0x14005ece0`) and `Force display to refresh after
every` (`0x14005ed24`) on the same dialog page and has **0** code references: it is the label
after the edit box. The status bar itself (`msctls_statusbar32`, control `0x65`) is created as
one empty pane in `sub_14000dafc` at `0x14000de9e`.

**Corrected again by a live run on 2026-12-18.** The bar is not silent, and the earlier claim
that "no `SB_SETTEXT` call exists, so nothing prints there" was a wrong inference from a static
search: opening a two-entry markup log left `StatusBar.Pane0` reading

    Elapsed time is 0h 0m 1s 377ms (1.377 seconds)

exactly the format above, the only status text the image contains (`checks/original/cmtrace_markup.json`).
Two captures of a longer log found the same pane empty, so the sentence belongs to the load and
is cleared or replaced later; how soon was not settled. The rebuild prints the same sentence with
its own `N entries` in front and `showing X of Y` behind, which are ours.

**Where the elapsed number does not come from.** The payload has three `QueryPerformanceCounter`
callers and none of them is this sentence. `0x1400117dc` is `__security_init_cookie` (the
stack-guard seed). `sub_14000f338` stores `QueryPerformanceCounter` into `DAT_14003cdb8` and
raises telemetry event 5; `sub_14000f210` computes `(now - DAT_14003cdb8) / 10000`, raises event
6 and calls `EventUnregister` — both to provider `A-MSTelDefault`, module `0x140035ca4`, version
`5.00.9128.1007`. Dividing the delta by `10000` with no `QueryPerformanceFrequency` call anywhere
is the usual "the counter runs at 10 MHz" assumption, so that value is milliseconds. The visible
format string `0x14005fa9e` still has **0** code references in the payload, so the numbers behind
the status-bar sentence remain unattributed; the rebuild times the load with its own clock and
formats the same sentence (`main.rs::elapsed_text`). Evidence `ev_deea1eb048f802f08a77e6e98749cd1c7b2d71054de56bf130f62a91591cb3ba`,
`ev_a8c3d9ad762155346065a19d4e6a5c52ac31ac77803f05e01d4fcd2881fcb214`,
`ev_a45f9adbb7b130c1fa412fa138800e1421c6b733aec4e493e7dc510e5d85f45d`.

## 9. Settings

Key: `Software\Microsoft\Trace32` (`0x1400364d8`). The rebuild keeps the same value names
in `<config>/osdfollow/settings.json`, because the registry is Windows-only. It still reads
`<config>/trace-log-viewer/settings.json` (the folder this program used before it was named
OSDFollow) when the new one has no file yet, so an upgrade keeps saved settings.

| Value name | Address | Default used by the rebuild |
|---|---|---|
| `Update Interval` | `0x140035f00` | **500 ms**, refused below 500 with the message above |
| `RefreshInterval` | `0x140035e78` | 0 (every line) |
| `HighlightText` | `0x140035dc0` | empty |
| `HighlightCaseSensitive` | `0x140035ed0` | off |
| `Highlight Color` | `0x140035fe8`, default `FFFF00` (`0x140035a50`) | `FFFF00` |
| `FilterText` / `FilterTextClause` | `0x140035da8` / `0x140035e50` | off |
| `FilterComponent` / `FilterComponentClause` | `0x140035f20` / `0x140035fb8` | off |
| `FilterThreadClause` | `0x140035ea8` | off |
| `ColumnState` | `0x140035e38` | all four columns shown |
| `PrintColumn` | `0x140035f40` | 0 |
| `Show Info Pane` | `0x140035588` (a second copy at `0x1400358c8`) | on |

## 10. How this rebuild differs, on purpose

* Settings live in a JSON file, not the registry (portable to Linux and macOS).
* Date/Time asks the running system for its formats (`locale.rs`): the same two calls as the
  original on Windows, the desktop locale's `%x`/`%X` elsewhere. A locale's Windows strings and
  the same locale's C-library strings can still differ in small ways (en-US Windows writes
  `12/17/2026 9:15:12 AM`, glibc writes `12/17/2026 09:15:12 AM`); no format table is baked in.
  One consequence of asking rather than formatting: in the `C` and `POSIX` locales, which a build
  container or a bare server has, glibc's `%x` is `12/17/26`, a two-digit year. That is what the
  rule produces, so the tests assert the shape (short date, one space, long time, no milliseconds)
  rather than the width of the year.
* The old-format timestamp shape at `0x140035120` is parsed (`parser.rs::legacy_timestamp_named`), and its month names come from the running system the way they came from Windows for the original. `sub_140008c0c` builds the original's table once, at log-window creation: it walks the nine locale ids stored at `0x1400359e0` — `0x800` (the machine's own), `0x804` and `0x404` (Chinese), `0x409` (English), `0x40c` (French), `0x407` (German), `0x11` (Japanese), `0x19` (Russian), `0x40a` (Spanish) — and asks each for `GetLocaleInfoW(lcid, 0x44 + i)` while `i < 0xd`. `0x44` is `LOCALE_SABBREVMONTHNAME1`, so the table holds the **twelve short names only**: the long ones sit at `0x38` (`LOCALE_SMONTHNAME1`) and are never asked for, so `December` is not a month and such a line keeps an empty Date/Time cell. An id the system cannot answer returns 0 and the walk moves on; the thirteenth ask (`0x44 + 12 = 0x50`) returns an empty string, stored against month 13 where no log token can reach it. `locale.rs::month_names` does the same walk on Windows and, off Windows, the same walk over the nine matching C locales with `%b`. Like the original the match is exact-case, because the token is hashed without being lowered (`0x140002772`), and a name the system does not know leaves the entry with no timestamp. Correcting two earlier notes here: that branch is not dead code (it is reached from `sub_1400022bc` at `0x14000270d` whenever the numeric shape's guard fails), and the table is **not** short-and-long — the long names are not in it. The month names that do sit in the shipped file, at `0x14002f73c` and `0x14002f8e8` next to the weekdays, `AM`/`PM` and `MM/dd/yy`, are the C runtime's own default-locale data and no parser code reads them.
* The Time filter row takes what you type: a full `MM-DD-YYYY HH:MM:SS` is compared as a
  timestamp, a bare `HH:MM:SS` as a time of day. The original always compares whole
  FILETIMEs; it builds its filter value from a date-and-time picker.
* The two highlight thread-id slots (`settings+0x400`, `+0x404`) are reached **without a dialog**:
  the Highlight box's word doubles as a thread number when it reads as one. See section 5.
* Error Lookup asks Windows for the text with `FormatMessageW`, which is what the original did, so a
  code with a message resource on the machine answers even when nothing here knows it. Off Windows
  there is no system table to ask, so a short built-in list covers the Win32, WMI and WinHTTP codes
  deployment logs print, and a code neither holds reports `Error not found` as the original did.
* The list is drawn by egui, so `NM_CUSTOMDRAW`, `LVM_*` and the `.lcf` list state have no
  counterpart; only their visible effects are rebuilt.

## 11. Added on request - not in the original

The person asked for one thing the shipped program never had: a button that restarts the
program with administrator rights (they had added it to their own earlier rebuilds). Nothing
below is evidence about CMTrace; it is this rebuild's own behaviour, listed so the two are
never confused.

### About dialog (added 2026-12-19)

The original's About box is a fixed resource string. This one prints the version from
`CARGO_PKG_VERSION` instead of a number typed into the interface, so the version a person reads is the
version of the binary they are running, and underneath it the commit and the target triple, so a report
can say which of the several binaries sharing one version number someone is holding. `--version` prints
the same line. Without git around - a source tarball, a package - the commit reads `unknown` rather than
being guessed.

The box also carries two links: this project's repository, and the person's own sponsorship pages.
Neither buys a feature, a priority or a telemetry hook; the README says the same thing in the same words.

### Asking about newer versions (added 2026-12-19)

The original is a file in a toolset and never asks anyone anything. This rebuild can ask GitHub once a
day whether a newer release exists - off until the person turns it on in Preferences, Windows only, and
through the system's own HTTP stack so proxy and certificate policy stays the machine's decision. The
notice names the version and opens the release page; nothing is downloaded and nothing replaces a
running file. Self-update is not implemented, and the reasons are written in the README and issue #2:
there is nothing to verify a download with until release assets are signed, and an update that raises a
consent dialog by itself, from a program people run elevated on a deployment machine, is
indistinguishable from malware behaviour.

### Error Lookup number base (decided 2026-12-19)

The box invites `Enter a decimal or 0x hex code`, which is the original's own string at
`0x14005f244`. What the original does with the characters was never decompiled: `FormatMessageW` is one
of its imports (the name sits at `0x14003a024`), but the instruction that turns the box's text into a
number is not in `MECHANICS.md`, and the binary is no longer on this machine to ask again. So this
rebuild follows its own label: `0x` means base 16, anything else means base 10, and the answer always
prints the code in hex (`0x00000046  The specified port is unknown.`), which is the one place a person
can see which reading was applied. Typing `70` therefore looks up 70, not 112.

Anyone who runs the original should type `70` and `0x70` into its Error Lookup box and write the two
answers here. If they disagree with this, change this section and the code together, not the label.

### Theme modes (asked for again on 2026-12-18)

CMTrace has no theme setting of any kind: `sub_140004ad8` calls `GetSysColor` while it draws
(section 4), so what it shows is whatever Windows reports, and classic Win32 system colours
stay light even when Windows 11 is set to dark. The three modes below are this rebuild's.

| Behaviour | This rebuild |
|---|---|
| Where | `Tools ▸ Theme ▸ Dark / Light / Follow OS`, and the same three radios on Preferences ▸ General under `Appearance` |
| Default | `Light`, which is the classic grey-and-white palette the original draws in |
| Live preview | the window changes as the radio is pressed; `Cancel` reverts, `OK` keeps it |
| Follow OS | the theme the window layer reports, re-read every frame. Where that comes from on each system, read from the libraries this build uses on 2026-12-18: Windows watches `WM_SETTINGCHANGE` and emits `ThemeChanged` (`winit-0.30.13` `platform_impl/windows/event_loop.rs:2423`-`:2437`), macOS observes `effectiveAppearance` (`platform_impl/macos/window_delegate.rs:477`), and `egui-winit-0.38.1` `src/lib.rs:512` forwards either into `Context::system_theme` - so both follow a theme switch while the window is open. No other window backend reports one, so `locale.rs` asks `gsettings get org.gnome.desktop.interface color-scheme` once at start-up and keeps the answer: GNOME and KDE get the right palette from the first frame, a theme switch there needs a restart, and a desktop with no gsettings keeps `Light`, as before |
| Storage | `theme` in `settings.json`; a settings file without it reads as `Light` |
| What follows the theme | menus, toolbar, tabs, dialogs, the log list background and its default text, typed fields, selection |
| What deliberately does not | the warning row (black on yellow) and error row (yellow on red), which are hard-coded in the original at `0x140004bdd`–`0x140004bf5` |
| Highlight rows | background is the stored colour as before; the text is now black on a light colour and white on a dark one, where the original always used black and could become unreadable |
| Picture one theme | `--screenshot x.png --theme dark\|light\|system`, without changing the saved choice |

| Behaviour | This rebuild |
|---|---|
| Where | `Restart as admin` button at the end of the toolbar; it reads `Administrator` and goes grey when already elevated |
| Am I elevated? | `GetTokenInformation(TokenElevation)` on our own token (`elevate::token_is_elevated`); outside Windows, `id -u` |
| Asking on Windows | `ShellExecuteExW` with the verb `runas` on our own executable - that is the UAC consent dialog |
| Pressing No on UAC | `ERROR_CANCELLED`: the window stays open and the status bar reads `Elevation was declined.` |
| What the new copy gets | `--tab <file>` for every open tab, in order, so it reopens the same logs; `--screenshot` is never repeated |
| This window | saved settings, then closed - only after the elevated copy has started |
| Linux / *BSD | `sudo` in a terminal emulator (the person's choice, 2026-12-18): the first of `x-terminal-emulator`, `gnome-terminal`, `mate-terminal`, `konsole`, `xfce4-terminal`, `lxterminal`, `xterm`, `alacritty`, `foot`, `kitty` that exists is started with `sudo <program> <open tabs>`; `pkexec` is no longer used |
| macOS | `osascript` `do shell script … with administrator privileges` (the person's choice, 2026-12-18): the system's own password dialog; cancelling it reads `Elevation was declined.` and the window stays open, as with UAC |
| Window title | `OSDFollow`, or `OSDFollow (Administrator)` when elevated |

Outside Windows the code has been *type-checked* for `x86_64-unknown-linux-gnu`,
`x86_64-unknown-freebsd` and `aarch64-apple-darwin` (cargo check, clean, tests included),
but never *run*: no macOS or BSD desktop was available, and neither the terminal-sudo list
nor the `osascript` prompt has been exercised anywhere. The UAC path here was verified only
as far as the elevation check itself: started normally the program reports `standard user`
in its status bar.

## 12. Menus, toolbar and dialogs

Read from the program's own `.rsrc` (menu `0x64`, dialog `0x65`, toolbar `0x66`, string
table), not from a screenshot: evidence `ev_a8003e08c77bb1bd3422466e7e7bd63dc1d90843a7835b4d98e4460aa893ab52`,
`ev_fe0bf155cd392a8e38586054ec8f50fcd517ca1da7461ca16d861c8f2a299e92`,
`ev_490ccdaaa892a13c6dc006c5a2e576952224d9b6288109e77ef8b5cdc876502b`,
`ev_879a8f1a00f64c1b31bc089da1ec5b8bf0a7b749e82466b56cf81407bdf0d455`. The addresses below
are the string-table entries inside the `.rsrc` blob (image-relative).

**There are four menus only: File, Tools, Window, Help.** No Edit menu, no View menu.

| File | | Tools | |
|---|---|---|---|
| `Open…` | `Ctrl+O` `0x14005d0e6` | `Find…` | `Ctrl+F` `0x14005d1ca` |
| `Open on Server…` | `Ctrl+Shift+O` `0x14005d104` | `Find Next` | `F3` `0x14005d20e` |
| `Print…` | `Ctrl+P` `0x14005d148` | `Find Previous` | `Shift+F3` |
| `Preferences…` | `0x14005d174` | `Copy to Clipboard` | `Ctrl+C` `0x14005d242` |
| `Exit` | `Alt+F4` `0x14005d19e` | `Highlight…` | `0x14005d280` |
| | | `Filter…` | `0x14005d2a0` |
| | | `Error Lookup…` | `Ctrl+L` `0x14005d2b8` |
| | | `Pause` | `Ctrl+U` `0x14005d2f4` |
| | | `Hide Details` | `Ctrl+H` `0x14005d314` |
| | | `Hide Info Pane` | `0x14005d342` |

`Window` holds `Cascade` (`0x14005d378`), `Tile Horizontally` and `Tile Vertically`: the
original opened one top-level window per log. `Help` holds `About` (`F1`, `0x14005d3ec`).

Toolbar tooltips, in the resource's order: `Open (Ctrl+O)` `0x14005fb2a`, `Copy to Clipboard`
`0x14005fb4a`, `Save As (Ctrl+S)` `0x14005fb80`, `Highlight` / `Find (Ctrl+F)` `0x14005fbaa`,
`Print` `0x14005fbdc`, `Pause` `0x14005fbfa`, `Open on Server` `0x1400600fa`, `Time Delta
(Ctrl+D)` `0x14006013a`, `Toggle Info Pane` `0x140060164`.

**What the bar actually holds** (live UIA capture, 2026-12-18): **eight** buttons of 23 x 22 px
in three groups - `Open`, `Open on Server`, `Print` | `Copy to Clipboard`, `Find`, `Highlight` |
`Pause`, `Toggle Info Pane` (command ids `40001`, `40016`, `40012`, `40003`, `40011`, `40010`,
`40013`, `40021`). A tooltip string in the table is not a button: `Save As` and `Time Delta`
have strings and keys but no button on the shipped bar, so `Save As` reaches the user nowhere in
the original. The rebuild keeps both visible after a separator of their own, marked in
`ui.rs`.

Dialog controls, with the label the resource actually holds:

| Dialog | Controls |
|---|---|
| Highlight `0x14005da32` | instruction line, `&Case sensitive` `0x14005db0e`, `<< Add` `0x14005dbfe`, `Remove >>` `0x14005dc26`, `Move Up` `0x14005dc56`, `Move Down` `0x14005dc82`. No colour control: the colour is on Preferences > General (`Select...`, `0x14005e9a6`, under `Highlight colour` `0x14005e936`) |
| Filter Settings `0x14005dfd6` | four rows `Filter when the …` `0x14005e14e`-`0x14005e2de`, two `SysDateTimePick32` time pickers |
| Find `0x14005ede6` | `Find what:` `0x14005ee2c`, `Match case` `0x14005ee84`, `Direction` `Up` / `Down`, `Find`, `Cancel` |
| Preferences `0x14005e74e` | three pages: `General`, `Printing` `0x14005ea36`, `Advanced` `0x14005ebf6` |
| Merge `0x14005e514` | `Merge selected files`, `Ignore existing lines` `0x14005e49c`; the same pair of ideas appears in `Save selected lines only` `0x14005dd02` |
| Entry Properties `0x14005e59e` | `Component:` / `Thread:` / `Date:` `0x14005e6aa` / `Time:` `0x14005e6ee` |
| Info pane | `Date/Time:` `0x14005efdc`, `Thread:` `0x14005f010`, `Component:` `0x14005f0a4`, `Source:` `0x14005f110` - four labels, no `Function` or `Line`. Live on 2026-12-18 they sit in **two rows** (`Date/Time:` and `Component:` above `Thread:` and `Source:`, labels at x 270 and 498, rows at y 716 and 735), the values in statics `1041`-`1045` next to them, and the entry's own text in a read-only edit (`1046`, 124 px tall) underneath. All four fields are empty for a line without attributes, which is what a legacy or plain line is |
| File > Open | filter `Log Files (*.log)` / `Old Log Files (*.lo_)` / `All Files` `0x14005f6f8` |
| Open on Server | site / server prompt `0x14005f95a` |

How this rebuild maps that (the deliberate gaps, none of which changes a label it does use):

* `Window > Cascade / Tile` cannot exist with one window holding tabs, so that menu lists the
  open logs (`Next Log` `Ctrl+Tab`, `Previous Log`, `Close Log`) instead.
* `File > Open on Server…` asks for a UNC path in a text field rather than browsing the
  network: a share is a path, and the path is what the reader needs.
* `Print…` writes a printable HTML page (section 10). It uses the `PrintColumn` count, the
  Courier New 10 pt and the ` | ` separator (`0x140035440`) the original's print path used.
* `Preferences > General > Select...` is a Win32 colour dialog. `rfd` 0.18 has no colour
  dialog, so the colour is a typed six-digit hex value with the three presets the original's
  registry default (`FFFF00`) sits among.
* `Ctrl+Shift+C` (Copy All), `Ctrl+I` (the original's `Hide Info Pane` has no key), the
  `Administrator` button and the `Merged: N files` tab bar are this build's, marked as such
  in the menus. `Ctrl+D` is not - it is the original's `Time Delta` key.
* A load selects the newest entry and fills the info pane before any click, read off the running
  original on 2026-12-18 (its read-only edit already held the last line of both test logs on
  open). The rebuild does the same, in `open`.

## 13. Copy to Clipboard — `sub_1400071d8`

The menu item `Copy to Clipboard` (`Ctrl+C`, string `0x14005d242`, tooltip `0x14005fb4a`) is
`sub_1400071d8` (evidence `ev_6223149f6747…`). It has two paths:

| Path | Condition | What goes over | Proof |
|---|---|---|---|
| info pane | `GetFocus()` is the info pane's edit (the window kept at `+0x66`) | only the span selected inside that edit | `SendMessageW(…, 0xb0 /* EM_GETSEL */)` at `0x140007286`, then `GetWindowTextLengthW` and `wmemmove_s` |
| log list | anything else | one line per selected row | `SendMessageW(list, 0x100c /* LVM_GETNEXTITEM */, index, 2 /* LVNI_SELECTED */)` at `0x1400073cc` and `0x1400074d7` |

Each selected row goes through the formatter `sub_140003b98` (called at `0x140007433`, evidence
`ev_0b5c690a112e…`), which walks the view's four column slots — the enabled flags at `view+8`,
the column order at `view+0x18` — and writes:

| Part | What the formatter writes | Proof |
|---|---|---|
| between columns | **TAB**, before every column but the first it writes | `0x1400350ac` is `09 00 00 00`; loaded at `0x140003c3e`, appended at `0x140003c4b` |
| Log Text | the message **verbatim**, tabs and line breaks kept | the column-0 case copies the entry's message string straight; the `0x09/0x0a/0x0d` skipping belongs to the drawn column (`sub_140004ad8` at `0x140004cd6`) |
| Component | the stored string, or **one space** when the entry has none | `0x140035174` is `20 00 00 00`, taken at `0x140003d4c` when `entry+0x24` is null |
| Date/Time | `GetDateFormatW(0x400, 1)`, a space, `GetTimeFormatW(0x400, 0)` — **`0x400` is `LOCALE_NEUTRAL`**, the invariant locale, while the list column asks `LOCALE_USER_DEFAULT` | `FileTimeToSystemTime` at `0x140003ca6`, date call at `0x140003ccf`, the space at `0x1400351b4` appended at `0x140003ce6`, time call at `0x140003d2c`; measured against Windows on 2026-12-18, the neutral answers for 17 July 2026 13:45:22 are `7/17/2026` and `1:45:22 PM` |
| Thread | `%lu (0x%04lX)` — zero-padded to four digits, unlike the list's `%lu (0x%lX)` | `0x1400354a8` loaded at `0x140003c7a`, formatted at `0x140003c8e` |

Between rows the caller appends the **CRLF** at `0x1400357e4` (`0d 00 0a 00`, at `0x140007446`),
then hands the text over with `OpenClipboard(main window)` → `EmptyClipboard` →
`SetClipboardData(0xd /* CF_UNICODETEXT */)` → `CloseClipboard`. When the allocation for the text
fails the user is told with `LoadStringW(0x22)` in a `MessageBoxW` (`0x140007380`).

Two things the formatter does that the rebuild does not, both recorded: it has no
empty-timestamp test — `FileTimeToSystemTime` is called on whatever the entry holds, so an entry
with no timestamp copies as the epoch date, where the rebuild leaves the cell empty (section 10)
— and it hands over the **message text alone** on its first branch (`0x140001560` at
`0x140003c09`), taken when the byte at `settings+0x7c` is 1 and the word at
`*(settings+0x80) + 0x214` has no column bit set (`& 0xfffffffd != 0`). No control has been
traced to that byte, and the rebuild gets to the same text by hiding the detail columns
(`Ctrl+H`), which leaves Log Text as the only column.

The rebuild's copy is `parser::row_text` (one row) and `parser::clipboard_text` (the rows joined
by CRLF), driven by `Settings::shown_columns` — the same list the log table draws with. It keeps
the tab, the verbatim Log Text, the single space for a missing Component, the invariant
Date/Time (`locale::date_time_neutral`) and the padded thread. `Copy to Clipboard` (Ctrl+C) takes
the selected row; `Copy All to Clipboard` covers the original's multi-row selection, in file
order. `--mechanics-check` measures all of it against this section.

## 14. How each value in `mechanics.json` was measured

The sheet is not taken on trust. `--mechanics-check <out.json>` runs this program's own
functions on fixed inputs and compares the answers with `mechanics.json`, entry by entry, so a
value that was guessed, or that drifted while the code changed, fails the run (exit code 1).
Colours are measured twice: once from the palette in memory and once by counting the pixels of
a `--screenshot` PNG (`--pixels light=shots/mech_light.png --pixels dark=shots/mech_dark.png`),
so a colour only counts when it is actually drawn. The report lists every sheet entry as
`match`, `differs`, `measured` (a value that states a rule rather than a string),
`documented difference` (an intended gap, section 10 or 11) or `unknown name` (the check asked
for something the sheet does not hold), and lists the entries no rule can reach with the reason.

Current run, 2026-12-18: **117 of 125 values measured — 101 match, 0 differ, 11 recorded, 5
intended differences**, report at `shots/mechanics-check.json` (`cargo run -- --mechanics-check
shots/mechanics-check.json --pixels light=shots/mech_light.png --pixels dark=shots/mech_dark.png`).

Everything else the sheet claims has now been checked against either the decompiled original or
this program's own behaviour. The 27 values no rule reaches are written out beside the report as
`shots/click-through.md`, a worksheet split by the click-through that can settle each one:

| Worksheet section | Values | Why only a person settles it |
|---|---|---|
| Both programs, Windows | 17 | the menus, dialogs, Preferences labels, the info-pane copy rules and the multi-row copy are known from `.rsrc` strings, dialog templates or code paths, never from the shipped window: CMTrace has to be open beside this program |
| OSDFollow only, Windows | 7 | the original's side is already on record — the 2026-12-18 UI Automation capture covers the toolbar order, `Save As` and both info-pane rows, its code settles the clipboard format, the Window menu is a decided difference — and elevation is ours alone, because CMTrace never asks for rights |
| OSDFollow only, macOS | 1 | `osascript` elevation is type-checked for `aarch64-apple-darwin` and has never run there; no CMTrace on macOS to compare with |
| OSDFollow only, Linux or the BSDs | 1 | `sudo` in a terminal emulator, type-checked for `x86_64-unknown-linux-gnu` and `-freebsd`, never run there |
| OSDFollow only, any system | 1 | the Theme controls, added by this rebuild |

Nothing in that table can be settled by a build, on GitHub or anywhere else: a runner reports the
same exit code whether they match or not. Everything else can be, and `--mechanics-check` needs no
window and no rights, so it runs headless:

```
cargo build --release
cargo test --release
cargo run --release -- --mechanics-check shots/mechanics-check.json
```

Without `--pixels` the colour rows fall back to the palette in memory (106 of 125 measured on
2026-12-18, still 0 differing), so a headless runner exits 0. The elevation rows are never run by
the check, on any platform, because they would prompt the person.

| Run | What it does |
|---|---|
| `--mechanics-check out.json` | parses `mechanics.json`, measures, writes the report and the `click-through.md` worksheet beside it, prints the summary; exits 1 on any `differs` or `unknown name` |
| `--pixels name=shot.png` | feeds a screenshot to the colour rows; without it those rows say "no screenshot given" and fail |
| `--screenshot shot.png [log]` | the picture the pixel rows count, taken unfocused after ~120 frames |

## Open questions

* Whether `0x140035064` (a single space, substituted for a null entry text at
  `0x140003231`) is reachable through the UI at all.

Resolved decisions:

* Which code writes `settings+0x400` / `+0x404` (the two highlight thread ids): **no dialog**.
  `sub_140003738` derives both from the Highlight box's own word — its decimal and hexadecimal
  readings (`sub_1400035ec`) — so a numeric word colours that thread. Rebuilt in
  `settings.rs` (`thread_ids_of_word` / `thread_matches_word`); measured as a match in
  `check/measures.rs::highlight` and unit-tested in `settings.rs`. (Closed 2026-12-18.)
* What the byte at `settings+0x7c` is: a column/copy **display mode**, initialised to `0`
  (multi-column — the form the rebuild always copies and which is already verified as a
  clipboard match). Value `1` selects a single "Log Text only" copy, loaded from the saved
  column state at window creation (`sub_140004074`, `0x140004074`) and read by the row
  formatter `sub_140003b98` (`0x140003b98`). No menu or dialog for that mode was found in the
  shipped image, so the rebuild keeps the default multi-column form. (Closed 2026-12-18.)

* Which elevation helper to use outside Windows (section 11): settled by the person on
  2026-12-18 - `sudo` in a terminal on Linux and the BSDs, `osascript` on macOS. The
  helpers are type-checked for those platforms but still unexercised on real desktops.
