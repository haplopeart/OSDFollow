//! Trace log syntax and entry classification.
//!
//! Rules transcribed from the decompiled original; see MECHANICS.md for addresses.

/// Severity of one entry. Mirrors the flag bits of the original (entry+0x58).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// How a file's lines are read. The original fixes a per-file format state (reader
/// `sub_140005878`, `+0x10a`) on the file's FIRST line: `strncmp(line, "<![LOG[", 7) == 0`
/// makes it markup (`2`), otherwise a line holding `$$<` makes it legacy (`0`), otherwise it
/// is plain (`1`). Detection runs only while the state is `-1`, so the first line locks the
/// format for the whole file - a non-markup, non-legacy first line makes everything after it
/// plain, including any later `<![LOG[` entry (which is then shown verbatim).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// First line starts with `<![LOG[` — state 2 (reader `strncmp`, narrow string 0x1400359c8).
    Markup,
    /// First line contains `$$<` (narrow `24 24 3C 00` at 0x14003592c) — state 0.
    Legacy,
    /// Neither: state 1, the line is shown as it is, with keyword severity only. Merging a
    /// file in state 1 raises "The file %s is not in a supported format for merging."
    Plain,
}

impl Format {
    /// Reader `sub_140005878`: `<![LOG[` at 0x140005f03 → markup, `$$<` (`FUN_140012474`) →
    /// legacy, else plain.
    pub fn detect(first_line: &str) -> Format {
        if first_line.starts_with("<![LOG[") {
            Format::Markup
        } else if first_line.contains("$$<") {
            Format::Legacy
        } else {
            Format::Plain
        }
    }
}

/// One parsed log entry.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Text between `<![LOG[` and `]LOG]!>`, or the raw line when there is no marker.
    pub text: String,
    pub component: String,
    /// The `file="…"` attribute, e.g. `utility.vbs:2942`.
    pub source: String,
    pub thread: Option<u32>,
    /// The `type="…"` attribute when present.
    pub kind: Option<u32>,
    /// Milliseconds since the epoch: used for sorting, merging and the time delta.
    pub when_ms: Option<i64>,
    /// Original text, kept for Copy and Save As.
    pub raw: String,
    /// 1-based line number inside the file this entry came from.
    pub line_no: usize,
    pub severity: Severity,
    /// True when the line carried trace attributes (flag 0x4).
    pub has_attributes: bool,
    /// True when a highlight word matched.
    pub highlighted: bool,
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        None
    } else {
        s.parse().ok()
    }
}

/// Reads `HH:MM:SS.mmm[+|-]ZZZ` in the `time` attribute. The zone tail is parsed away:
/// the original stores it (entry+0x54) but never displays it.
fn parse_time(s: &str) -> Option<(u32, u32, u32, u32)> {
    let (clock, tail) = match s.split_once('.') {
        Some((c, t)) => (c, t),
        None => (s, ""),
    };
    let mut it = clock.split(':');
    let h = digits(it.next()?)?;
    let mi = digits(it.next()?)?;
    let se = digits(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    // The milliseconds and the zone offset are glued together: "015+060".
    let cut = tail.find(['+', '-']).unwrap_or(tail.len().min(3));
    let ms = digits(&tail[..cut])?;
    Some((h, mi, se, ms))
}

/// The `thread` attribute is a decimal id, sometimes written in hex.
fn parse_thread(value: &str) -> Option<u32> {
    let value = value.trim();
    match value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => digits(value),
    }
}

/// Reads `MM-DD-YYYY`.
pub fn parse_date(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.split(['-', '/']);
    let a = digits(it.next()?)?;
    let b = digits(it.next()?)?;
    let y = digits(it.next()?)?;
    Some((a, b, y))
}

/// Inverse of `days_from_civil`.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl Entry {
    pub fn new(raw: impl Into<String>) -> Self {
        let raw = raw.into();
        Self {
            highlighted: false,
            text: raw.clone(),
            component: String::new(),
            source: String::new(),
            thread: None,
            kind: None,
            when_ms: None,
            line_no: 0,
            severity: Severity::Info,
            has_attributes: false,
            raw,
        }
    }

    /// The entry's wall-clock fields, or `None` when the line carried no timestamp - which is
    /// what the original tests with `cmp [rcx], r14` at `0x140004f2a` before it formats.
    pub fn stamp(&self) -> Option<crate::locale::Stamp> {
        let ms = self.when_ms?;
        let (y, mo, d) = civil_from_days(ms.div_euclid(86_400_000));
        let t = ms.rem_euclid(86_400_000);
        Some((
            y as u16,
            mo as u16,
            d as u16,
            (t / 3_600_000) as u16,
            (t / 60_000 % 60) as u16,
            (t / 1000 % 60) as u16,
        ))
    }

    /// The `Date/Time` column: the system's own short date, a space, the system's own long
    /// time, with neither the milliseconds nor the zone - see `crate::locale` for both calls
    /// and their addresses. An entry without a timestamp gets an empty cell, as the original
    /// does; the timestamp itself is kept to the millisecond internally.
    pub fn date_time_display(&self) -> String {
        match self.stamp() {
            Some(stamp) => crate::locale::date_time(stamp),
            None => String::new(),
        }
    }

    /// The Date/Time cell of the **clipboard** text: the invariant locale's, because the copy
    /// formatter asks `LOCALE_NEUTRAL` (`0x400`) where the list asks the user's - see
    /// `crate::locale::date_time_neutral`. Empty with no timestamp, like the list.
    pub fn date_time_copied(&self) -> String {
        match self.stamp() {
            Some(stamp) => crate::locale::date_time_neutral(stamp),
            None => String::new(),
        }
    }

    /// The same value split into the Date and Time fields the Entry Properties dialog
    /// shows on separate rows (0x14005e6aa "Date:" and 0x14005e6ee "Time:"). Formatted in
    /// halves rather than split apart: a locale's short date contains spaces of its own.
    pub fn date_parts(&self) -> (String, String) {
        match self.stamp() {
            Some(stamp) => (crate::locale::date(stamp), crate::locale::time(stamp)),
            None => (String::new(), String::new()),
        }
    }

    /// The `Thread` column: `%lu (0x%lX)` (0x1400355e0, used by the list draw at 0x140004f05
    /// and by the info pane at 0x140005738). Printing pads it — see `export_thread`.
    pub fn thread_display(&self) -> String {
        match self.thread {
            Some(t) => format!("{t} (0x{t:X})"),
            None => String::new(),
        }
    }

    /// The printed form of the thread column, `%-4lu (0x%04lX)` (0x140035478 at 0x1400039ff).
    pub fn export_thread(&self) -> String {
        match self.thread {
            Some(t) => format!("{t:<4} (0x{t:04X})"),
            None => String::new(),
        }
    }
}

/// Keyword rules for the old (legacy) format only (`sub_1400022bc` at 0x140002464),
/// applied to the lower-cased text: "error" (0x140035078) is an error; "fail" (0x140035088)
/// is an error unless the line also says "failover" (0x140035098); otherwise "warn"
/// (0x1400350b0) is a warning. A line that only mentions "failover" gets no colour at all.
///
/// Here `fail` + `failover` still falls through to the "warn" test (0x1400024a3 is reached),
/// so `fail failover warn` is yellow. An unrecognised file differs - see `plain_severity`.
pub fn keyword_severity(text: &str) -> Option<Severity> {
    let low = text.to_lowercase();
    if low.contains("error") || (low.contains("fail") && !low.contains("failover")) {
        return Some(Severity::Error);
    }
    if low.contains("warn") {
        return Some(Severity::Warning);
    }
    None
}

/// Keyword rules for an unrecognised (plain) file, straight from the dispatcher
/// `sub_140002ea4` (failover test at 0x140002f70). It reads the lower-cased line as:
/// "error" (0x1400351e8) -> error; else "fail" (0x140035400): if the line also says
/// "failover" (0x140035410) it jumps to the end with **no colour at all**, otherwise error;
/// only when there is no "fail" does it test "warn" (0x140035428) -> warning.
///
/// This is why a plain line holding `fail` AND `failover` AND `warn` stays uncoloured here,
/// whereas the old-format parser (`keyword_severity`) turns it yellow.
pub fn plain_severity(text: &str) -> Option<Severity> {
    let low = text.to_lowercase();
    if low.contains("error") {
        return Some(Severity::Error);
    }
    if low.contains("fail") {
        // "failover" short-circuits to no colour before "warn" is ever tested.
        return if low.contains("failover") {
            None
        } else {
            Some(Severity::Error)
        };
    }
    if low.contains("warn") {
        Some(Severity::Warning)
    } else {
        None
    }
}

/// The markup parser tests only for "fail" without "failover" (0x1400351a8,
/// 0x1400351b8), on the lower-cased first 99 characters of the entry text:
/// `swprintf(buf, 100, "%s", text)` at 0x140002a00 followed by `_wcslwr`.
/// It never looks at "error" or "warn", so a `type="1"` line mentioning an
/// error stays uncoloured.
pub fn mentions_fail(text: &str) -> bool {
    let head: String = text.to_lowercase().chars().take(99).collect();
    head.contains("fail") && !head.contains("failover")
}

/// `<![LOG[ text ]LOG]!> <time="…" date="…" …>` — parser `sub_1400028ec`.
/// Returns `None` when the attribute part carries no `" type="` (0x1400351d0, tested at
/// 0x140002c07): the original then throws the marker text away and shows the raw line.
fn parse_markup(text: &str, attrs: &str) -> Option<Entry> {
    if !attrs.contains("\" type=\"") {
        return None;
    }
    let mut e = Entry::new(text);
    e.has_attributes = true;
    for (key, value) in attributes(attrs) {
        match key.as_str() {
            "time" => {
                let (h, mi, s, ms) = parse_time(&value)?;
                e.when_ms =
                    Some(h as i64 * 3_600_000 + mi as i64 * 60_000 + s as i64 * 1_000 + ms as i64);
            }
            "date" => {
                if let Some((mo, d, y)) = parse_date(&value) {
                    let time_of_day = e.when_ms.unwrap_or(0).rem_euclid(86_400_000);
                    e.when_ms = Some(
                        days_from_civil(y as i64, mo as i64, d as i64) * 86_400_000 + time_of_day,
                    );
                }
            }
            "component" => e.component = value,
            "file" => e.source = value,
            "thread" => e.thread = parse_thread(&value),
            "type" => e.kind = digits(&value),
            _ => {}
        }
    }
    // Flags: 4 for "has attributes", 0x14 when type is 2, 0xc when type is 3, and bit 8
    // (error) when the text says "fail" without "failover" — 0x140002de0.
    e.severity = match e.kind {
        Some(2) => Severity::Warning,
        Some(3) => Severity::Error,
        _ => Severity::Info,
    };
    if mentions_fail(&e.text) {
        e.severity = Severity::Error;
    }
    Some(e)
}

/// Splits `key="value" key2="value2" …` after the closing marker.
fn attributes(mut s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    while let Some(eq) = s.find('=') {
        // The first attribute arrives with the '<' of `> <time="…"` still attached.
        let key = s[..eq].trim().trim_start_matches('<');
        let rest = &s[eq + 1..];
        let value = match rest.strip_prefix('"') {
            Some(q) => match q.find('"') {
                Some(end) => {
                    s = &q[end + 1..];
                    &q[..end]
                }
                None => {
                    s = "";
                    q
                }
            },
            None => match rest.find(' ') {
                Some(end) => {
                    s = &rest[end + 1..];
                    &rest[..end]
                }
                None => {
                    s = "";
                    rest
                }
            },
        };
        if !key.is_empty() {
            out.push((key.to_lowercase(), value.to_owned()));
        }
    }
    out
}

/// The `<…>` groups that follow `after`, each taken from two characters past its `<`:
/// the old format opens a group with `<$`, and the original reads the value from
/// `wcschr('<') + 2` up to the next `>` (`sub_1400022bc` at 0x1400026c5).
fn groups(after: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = after;
    while let Some(lt) = rest.find('<') {
        let body = &rest[lt + 1..];
        let Some(gt) = body.find('>') else { break };
        let start = body.char_indices().nth(1).map_or(gt, |(i, _)| i).min(gt);
        out.push(&body[start..gt]);
        rest = &body[gt + 1..];
    }
    out
}

/// Template 0x1400350c0, `MM-DD-YYYY HH:MM:SS.mmm±ZZZZZ`. The original only tries it when
/// the group is at least 21 characters with '-' as its third and sixth character
/// (`sub_1400022bc` at 0x140002662 and 0x140002669); every other shape goes to the second
/// template, 0x140035120 - see `legacy_timestamp_named`.
fn legacy_timestamp(group: &str) -> Option<i64> {
    let b = group.as_bytes();
    if b.len() < 21 || b[2] != b'-' || b[5] != b'-' {
        return legacy_timestamp_named(group);
    }
    let (date, clock) = group.split_once(' ')?;
    let (mo, d, y) = parse_date(date)?;
    let clock = clock.split(['+', '-']).next()?;
    let (h, mi, s, ms) = parse_time(clock)?;
    Some(
        days_from_civil(y as i64, mo as i64, d as i64) * 86_400_000
            + h as i64 * 3_600_000
            + mi as i64 * 60_000
            + s as i64 * 1_000
            + ms as i64,
    )
}

/// Template 0x140035120, `%s %s %hu %hu:%hu:%hu.%hu %hu %[a-zA-Z ]`, called at
/// `sub_1400022bc` + 0x14000270d. The order of its outputs is the order of the vararg slots
/// set just before that call (`0x1400026ff` - `0x140002709`), read against the `SYSTEMTIME`
/// the same stack frame holds:
///
/// | Conversion | Slot | Field |
/// |---|---|---|
/// | `%s` | `r8` = `rbp-0x20` | a first token that is read and thrown away |
/// | `%s` | `r9` = `rbp-0x38` | the month name, hashed at `0x140002772` against the start-up locale table; the value found replaces `wMonth` |
/// | `%hu` | `rbp-0x62` | `wDay` |
/// | `%hu` `:` `%hu` `:` `%hu` | `rbp-0x60`, `-0x5e`, `-0x5c` | `wHour`, `wMinute`, `wSecond` |
/// | `.%hu` | `rbp-0x5a` | `wMilliseconds` |
/// | `%hu` | `rbp-0x68` | `wYear` |
/// | `%[a-zA-Z ]` | `rbp+0xa0` | trailing zone letters, kept and never used |
///
/// So the shape is `<ignored> <Month name> <day> <HH:MM:SS.mmm> <year> <letters>`, e.g.
/// `Wed Dec 17 09:15:12.001 2026 GMT`. A name the locale table does not hold leaves the month
/// 0, `SystemTimeToFileTime` then fails and the entry keeps its zero timestamp - an empty
/// Date/Time cell, which is what this returns in that case too.
fn legacy_timestamp_named(group: &str) -> Option<i64> {
    let mut words = group.split_whitespace();
    words.next()?;
    let month = crate::locale::month_number(words.next()?)? as i64;
    let day = digits(words.next()?)? as i64;
    let (h, mi, s, ms) = parse_time(words.next()?)?;
    let year = digits(words.next()?)? as i64;
    Some(
        days_from_civil(year, month, day) * 86_400_000
            + h as i64 * 3_600_000
            + mi as i64 * 60_000
            + s as i64 * 1_000
            + ms as i64,
    )
}

/// `thread=%lu (0x%lX)` — template 0x140035178, the third group of an old-format line.
fn legacy_thread(group: &str) -> Option<u32> {
    digits(group.strip_prefix("thread=")?.split([' ', '(']).next()?)
}

/// An old-format line (`sub_1400022bc`): the message, then a `$$<$component><$timestamp>
/// <$thread=…>` tail. The rules, read off the instructions:
///
/// * the LAST `$$` is the one that counts (`0x1400359a8`, loop at `0x140002357`);
/// * the `<…>` groups after it are counted with `wcspbrk` on `<\r\n` and `>\r\n`
///   (`0x140002377`, `0x14000239a`) and there must be three or more (`0x1400023c9`);
/// * only then is flag 4 set and ONE leading `~` dropped (`0x1400023da`), and the log text
///   **stops at the `$$`** — the tail is never shown as message text (`0x1400023e5`);
/// * otherwise the whole line is the log text (`0x1400023eb`);
/// * either way the end is trimmed of spaces and `~` in any order (`0x1400023f9`), and the
///   keyword colour is tested on that same trimmed text (`0x14000244b`).
fn parse_legacy(line: &str) -> Entry {
    let at = line.rfind("$$");
    let found = at.map_or(Vec::new(), |i| groups(&line[i..]));
    let attrs = found.len() > 2;
    let start = usize::from(attrs && line.starts_with('~'));
    let end = match at {
        Some(i) if attrs => i,
        _ => line.len(),
    };
    let text = line[start..end].trim_end_matches([' ', '~']);
    let mut e = Entry::new(text);
    if let Some(k) = keyword_severity(text) {
        e.severity = k;
    }
    if !attrs {
        return e;
    }
    e.has_attributes = true;
    e.component = found[0].to_owned();
    e.when_ms = legacy_timestamp(found[1]);
    e.thread = legacy_thread(found[2]);
    e
}

/// The Log Text column hides TAB, LF and CR (`sub_140004ad8` at `0x140004cd6` copies the
/// text without 0x09/0x0a/0x0d when `DAT_14003ba04` is set; that byte is written once at
/// `0x14000db3e` from `sub_1400103f0`, a `VerifyVersionInfoW` for Windows 6.0 or newer, so
/// it is set on every machine this runs on). Copy, Save As, Find and the info pane keep the
/// text as it is — only the column strips it.
pub fn column_text(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], "")
}

/// One row of the text `Copy to Clipboard` hands over, read out of `sub_1400071d8` and the
/// row formatter `sub_140003b98` it calls once per selected entry:
///
/// * the shown columns, in order, joined with the **tab** at `0x1400350ac` (loaded at
///   `0x140003c3e`), so a paste lands in spreadsheet cells;
/// * the Log Text **verbatim**, tabs and line breaks included - the stripping above is only
///   for the drawn column;
/// * an entry with no Component is a **single space** (`0x140035174`, taken at `0x140003d4c`
///   when the entry's component string pointer is null);
/// * the Thread here is `%lu (0x%04lX)` (`0x1400354a8` at `0x140003c7a`), zero-padded to
///   four digits, unlike the list's `%lu (0x%lX)`;
/// * Date/Time in the **invariant** locale (`LOCALE_NEUTRAL`, `0x400`) rather than the user's:
///   `GetDateFormatW(0x400, 1)` at `0x140003ccf`, the space at `0x1400351b4` appended at
///   `0x140003ce6`, `GetTimeFormatW(0x400, 0)` at `0x140003d2c` - see
///   [`crate::locale::date_time_neutral`];
/// * rows are joined with the **CRLF** at `0x1400357e4` (`0d 00 0a 00`, appended at
///   `0x140007446`).
///
/// The formatter's first branch hands over the Log Text alone - `0x140001560` at
/// `0x140003c09` - taken when the byte at `settings+0x7c` is 1 and the word at
/// `*(settings+0x80)+0x214` has no column bit set. Nothing has been traced to that byte, and
/// hiding the detail columns (Ctrl+H) gives the same text here, so no separate mode is kept.
///
/// The formatter has no empty-timestamp test, unlike the list draw: an entry with no timestamp
/// would come out as the epoch date (`FileTimeToSystemTime` at `0x140003ca6` is called on
/// whatever the entry holds). This build keeps that cell empty, as MECHANICS.md 10 records, and
/// selects one row at a time, so `Copy All to Clipboard` covers the multi-row case.
pub fn row_text(entry: &Entry, shown: &[usize]) -> String {
    shown
        .iter()
        .map(|column| match column {
            0 => entry.text.clone(),
            1 => {
                if entry.component.is_empty() {
                    " ".to_owned()
                } else {
                    entry.component.clone()
                }
            }
            2 => entry.date_time_copied(),
            _ => match entry.thread {
                Some(t) => format!("{t} (0x{t:04X})"),
                None => String::new(),
            },
        })
        .collect::<Vec<_>>()
        .join("\t")
}

/// The clipboard text for a set of rows: the row text of each entry in order, joined by the
/// **CRLF** at `0x1400357e4` (appended after every row at `0x140007446` in `sub_1400071d8`),
/// handed over as `CF_UNICODETEXT` (`SetClipboardData(0xd)`).
pub fn clipboard_text<'a>(entries: impl Iterator<Item = &'a Entry>, shown: &[usize]) -> String {
    entries
        .map(|entry| row_text(entry, shown))
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Turns raw file lines into entries the way the original's reader does
/// (`sub_140005878`): the format is decided once, from the file's first line; a markup
/// entry runs to the first line break after `]LOG]!>`, and its line breaks become CRLF.
pub struct LineAccumulator {
    format: Option<Format>,
    open: Option<(String, usize)>,
}

/// The markers, at 0x1400359d0 and 0x140035a20.
const OPEN: &str = "<![LOG[";
const CLOSE: &str = "]LOG]!>";

/// The reader keeps at most `0x2000` characters of a line and replaces the last three with
/// dots: `if (0x2000 < len) { len = 0x2000; _Str1[0x1ffd] = _Str1[0x1ffe] = _Str1[0x1fff] = '.' }`
/// in `sub_140005878` (`LAB_1400061dc` and the same rule at `code_r0x000140006064`).
const MAX_LINE: usize = 0x2000;

/// Cuts a physical line the way the reader does: 8192 characters, the last three of them dots.
fn cap_line(line: &str) -> std::borrow::Cow<'_, str> {
    // A char is at least one byte, so a short byte count rules the test out for good.
    if line.len() <= MAX_LINE {
        return std::borrow::Cow::Borrowed(line);
    }
    let mut keep: String = line.chars().take(MAX_LINE - 3).collect();
    keep.push_str("...");
    std::borrow::Cow::Owned(keep)
}

impl Default for LineAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

impl LineAccumulator {
    /// The format the file's first line chose, or nothing before the first line. Reader
    /// sub_140005878 keeps the same fact in its +0x10a state byte.
    pub fn format(&self) -> Option<Format> {
        self.format
    }

    pub fn new() -> Self {
        Self {
            format: None,
            open: None,
        }
    }

    /// Feeds one file line. Returns `None` while a multi-line markup entry is still open.
    /// The first line fixes the format (`sub_140005878`): a plain first line locks the whole
    /// file to plain, so a later `<![LOG[` entry is dispatched to the plain branch and shown
    /// verbatim rather than parsed as markup.
    pub fn push(&mut self, line: &str, line_no: usize) -> Option<Entry> {
        // The reader caps every physical line before it reaches any parser.
        let line = cap_line(line);
        if self.format.is_none() {
            self.format = Some(Format::detect(&line));
        }
        match self.format {
            Some(Format::Markup) => self.markup(&line, line_no),
            Some(Format::Legacy) => Some(entry(parse_legacy(&line), line_no)),
            None | Some(Format::Plain) => Some(entry(parse_plain(&line), line_no)),
        }
    }

    fn markup(&mut self, line: &str, line_no: usize) -> Option<Entry> {
        if let Some((acc, first)) = self.open.take() {
            match line.find(CLOSE) {
                Some(idx) => {
                    let joined = format!("{acc}\n{}", &line[..idx]);
                    let raw = format!("{acc}\n{line}");
                    let text = to_crlf(&joined);
                    let e = parse_markup(&text, &line[idx + CLOSE.len()..])
                        .unwrap_or_else(|| Entry::new(to_crlf(&raw)));
                    return Some(entry(e, first));
                }
                // Still open: keep the line, marker or no marker.
                None if line.starts_with(OPEN) => {
                    self.open = Some((format!("{acc}\n{}", &line[OPEN.len()..]), first))
                }
                None => self.open = Some((format!("{acc}\n{line}"), first)),
            }
            return None;
        }
        let Some(body) = line.strip_prefix(OPEN) else {
            // `sub_1400028ec` only accepts the marker at the very start of the line and
            // stores anything else verbatim, with no colour from keywords.
            return Some(entry(Entry::new(line), line_no));
        };
        match body.find(CLOSE) {
            Some(close) => {
                let e = parse_markup(&body[..close], &body[close + CLOSE.len()..])
                    .unwrap_or_else(|| Entry::new(line));
                Some(entry(e, line_no))
            }
            None => {
                self.open = Some((body.to_owned(), line_no));
                None
            }
        }
    }

    /// Flushes an entry that was still open when the file stopped growing. The original
    /// appends a newline at end of file and emits the line as it stands.
    pub fn finish(&mut self) -> Option<Entry> {
        let (acc, first) = self.open.take()?;
        Some(entry(Entry::new(to_crlf(&acc)), first))
    }
}

fn entry(mut e: Entry, line_no: usize) -> Entry {
    e.line_no = line_no;
    e
}

/// A line of a file the original could not recognise (`sub_140002ea4`, the branch that is
/// neither markup nor old format): stored exactly as it is, coloured by `plain_severity`
/// (the dispatcher's own keyword order, where `fail` + `failover` yields no colour).
fn parse_plain(line: &str) -> Entry {
    let mut e = Entry::new(line);
    if let Some(k) = plain_severity(line) {
        e.severity = k;
    }
    e
}

/// Every line break inside one entry becomes CRLF (`0x000a000d` written word-wise in
/// `sub_1400028ec`), so a multi-line message keeps its shape.
fn to_crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Re-parses a whole log.
pub fn parse_all(text: &str) -> Vec<Entry> {
    let mut acc = LineAccumulator::new();
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if let Some(mut e) = acc.push(line, i + 1) {
            // A multi-line entry keeps the line it started on.
            if e.line_no == 0 {
                e.line_no = i + 1;
            }
            out.push(e);
        }
    }
    out.extend(acc.finish());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = "<![LOG[Property(s) successfully imported]LOG]!><time=\"13:45:22.015+060\" date=\"12-17-2026\" component=\"ZTIGather\" context=\"\" type=\"1\" thread=\"6580\" file=\"utility.vbs:2942\">";

    #[test]
    fn markup_line_fills_every_column() {
        let entries = parse_all(LINE);
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.text, "Property(s) successfully imported");
        assert_eq!(e.component, "ZTIGather");
        assert_eq!(e.source, "utility.vbs:2942");
        assert_eq!(e.thread, Some(6580));
        assert_eq!(e.thread_display(), "6580 (0x19B4)");
        assert_eq!(e.export_thread(), "6580 (0x19B4)");
        // The column is the machine's own format (see `locale`), so the stamp behind it is
        // what is checked here: no milliseconds and no zone reach it.
        assert_eq!(e.stamp(), Some((2026, 12, 17, 13, 45, 22)));
        // The column is exactly the locale's rendering of that stamp, whatever shape the machine's
        // short date and long time happen to have.
        assert_eq!(
            e.date_time_display(),
            crate::locale::date_time((2026, 12, 17, 13, 45, 22))
        );
        assert_eq!(e.severity, Severity::Info);
        assert!(e.has_attributes);
    }

    #[test]
    fn clipboard_row_follows_the_original_formatter() {
        // sub_140003b98: the shown columns joined with a tab (0x1400350ac), Date/Time in the
        // invariant locale (0x400), the thread as `%lu (0x%04lX)`.
        let e = &parse_all(LINE)[0];
        assert_eq!(
            row_text(e, &[0, 1, 2, 3]),
            "Property(s) successfully imported\tZTIGather\t12/17/2026 1:45:22 PM\t6580 (0x19B4)"
        );
        // An entry with no Component is the single space at 0x140035174, not nothing, and the
        // Log-Text-only branch (the formatter's first one) leaves just the message.
        let plain = &parse_all("a bare line")[0];
        assert_eq!(row_text(plain, &[0, 1]), "a bare line\t ");
        assert_eq!(row_text(e, &[0]), "Property(s) successfully imported");
        // Rows are separated by the CRLF at 0x1400357e4.
        assert_eq!(
            clipboard_text([e, plain].iter().copied(), &[0]),
            "Property(s) successfully imported\r\na bare line"
        );
    }

    #[test]
    fn type_attribute_sets_severity() {
        assert_eq!(
            parse_all("<![LOG[ok]LOG]!><time=\"1:2:3.4+0\" date=\"01-02-2026\" type=\"2\">")[0]
                .severity,
            Severity::Warning
        );
        assert_eq!(
            parse_all("<![LOG[ok]LOG]!><time=\"1:2:3.4+0\" date=\"01-02-2026\" type=\"3\">")[0]
                .severity,
            Severity::Error
        );
    }

    #[test]
    fn markup_only_colours_on_fail() {
        // sub_1400028ec tests "fail" without "failover" and nothing else: an info line
        // that mentions an error stays uncoloured, a warning that failed turns red.
        let lines = "<![LOG[an error happened]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\">\n<![LOG[the copy failed]LOG]!><time=\"1:1:1.2\" date=\"01-01-2026\" type=\"1\">\n<![LOG[failover cluster found]LOG]!><time=\"1:1:1.3\" date=\"01-01-2026\" type=\"1\">\n<![LOG[a warning here]LOG]!><time=\"1:1:1.4\" date=\"01-01-2026\" type=\"2\">\n<![LOG[the install failed]LOG]!><time=\"1:1:1.5\" date=\"01-01-2026\" type=\"2\">";
        let kinds: Vec<Severity> = parse_all(lines).iter().map(|e| e.severity).collect();
        assert_eq!(
            kinds,
            vec![
                Severity::Info,
                Severity::Error,
                Severity::Info,
                Severity::Warning,
                Severity::Error
            ]
        );
    }

    #[test]
    fn fail_keyword_only_reads_the_first_99_characters() {
        assert!(mentions_fail(&format!("{}fail", "x".repeat(95))));
        assert!(!mentions_fail(&format!("{}fail", "x".repeat(96))));
    }

    #[test]
    fn markup_line_without_type_shows_the_raw_line() {
        let line = "<![LOG[note]LOG]!> written by hand";
        let e = &parse_all(line)[0];
        assert_eq!(e.text, line);
        assert!(!e.has_attributes);
    }

    #[test]
    fn a_markup_files_plain_lines_are_not_coloured() {
        // Format is decided by the first line; a following line without the marker is
        // stored verbatim by sub_1400028ec, keywords included.
        let lines = format!("{LINE}\nthis line mentions an error");
        let entries = parse_all(&lines);
        assert_eq!(entries[1].text, "this line mentions an error");
        assert_eq!(entries[1].severity, Severity::Info);
    }

    #[test]
    fn multi_line_entry_joins_with_crlf() {
        let entries = parse_all(
            "<![LOG[first line\nsecond line]LOG]!><time=\"1:1:2.0\" date=\"01-01-2026\" type=\"1\">",
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].text, "first line\r\nsecond line");
        assert_eq!(entries[0].line_no, 1);
    }

    #[test]
    fn legacy_line_reads_the_dollar_groups() {
        // sub_1400022bc: last $$, three or more <…> groups, values two characters past '<',
        // one leading ~ dropped and the tail cut off the log text at the $$.
        let line = "~Copying the file.$$<$ZTIGather><$12-17-2026 09:15:12.001+06000><$thread=6580 (0x19B4)>  ";
        let entries = parse_all(line);
        let e = &entries[0];
        assert_eq!(e.text, "Copying the file.");
        assert_eq!(e.component, "ZTIGather");
        assert_eq!(e.thread, Some(6580));
        assert_eq!(e.stamp(), Some((2026, 12, 17, 9, 15, 12)));
        assert!(e.has_attributes);
    }

    #[test]
    fn legacy_line_with_a_month_name_uses_the_systems_own_names() {
        // 0x140035120, tried when the numeric guard fails. The month token has to be the
        // running system's own spelling, exactly as in the original, so the test asks for it.
        let month = crate::locale::month_names()
            .into_iter()
            .find(|(_, number)| *number == 7)
            .map(|(name, _)| name);
        let Some(month) = month else { return };
        let line = format!(
            "Note.$$<$ZTIGather><$Wed {month} 17 13:45:22.015 2026 UTC><$thread=6580 (0x19B4)>"
        );
        let e = &parse_all(&line)[0];
        assert_eq!(e.stamp(), Some((2026, 7, 17, 13, 45, 22)));
        // A name the locale does not know leaves the entry with no timestamp, as a failed
        // SystemTimeToFileTime did in the original.
        let wrong =
            "Note.$$<$ZTIGather><$Wed Xyz 17 13:45:22.015 2026 UTC><$thread=1 (0x1)>".to_string();
        assert_eq!(parse_all(&wrong)[0].stamp(), None);
    }

    #[test]
    fn legacy_line_without_three_groups_keeps_the_line() {
        // No 0x1400023d6 branch: no flag 4, no ~ removal, and the whole line is the text.
        let e = &parse_all("~just a note.$$<one><two>")[0];
        assert_eq!(e.text, "~just a note.$$<one><two>");
        assert!(!e.has_attributes);
    }

    #[test]
    fn trailing_spaces_and_tildes_go_in_any_order() {
        // The original's one loop at 0x1400023f9 trims both characters together.
        let e = &parse_all("done~ ~ $$<$c><$t><$thread=1 (0x1)>")[0];
        assert_eq!(e.text, "done");
    }

    #[test]
    fn legacy_and_plain_lines_use_the_keyword_rules() {
        let e = &parse_all("the copy failed")[0]; // no $$< anywhere → plain format
        assert_eq!(e.severity, Severity::Error);
        let e = &parse_all("a failover was attempted")[0];
        assert_eq!(e.severity, Severity::Info, "failover alone is not coloured");
        let e = &parse_all("please warn the operator")[0];
        assert_eq!(e.severity, Severity::Warning);
        // The keyword test uses the trimmed message only: 0x14000244b copies that text, so
        // "error" inside the $$ tail is not seen.
        let e = &parse_all("an error and a failover$$<$c><$t><$thread=1 (0x1)>")[0];
        assert_eq!(e.severity, Severity::Error);
        let e = &parse_all("copying files$$<$error.cxx><$t><$thread=1 (0x1)>")[0];
        assert_eq!(
            e.severity,
            Severity::Info,
            "the tail is not part of the text"
        );
    }

    #[test]
    fn a_plain_failover_warning_is_not_coloured() {
        // sub_140002ea4 jumps to the end once `fail` and `failover` are both present, before
        // it ever tests `warn`, so this plain line stays uncoloured...
        let e = &parse_all("failover requested, the retry failed, warn the team")[0];
        assert_eq!(e.severity, Severity::Info);
        // ...but the old-format parser colours the same words yellow (keyword_severity
        // reaches the warn test at 0x1400024a3).
        let e =
            &parse_all("failover requested, failed, warn the team$$<$c><$t><$thread=1 (0x1)>")[0];
        assert_eq!(e.severity, Severity::Warning);
    }

    #[test]
    fn a_plain_first_line_locks_the_whole_file() {
        // sub_140005878 fixes the format on the FIRST line: a non-markup/non-legacy first
        // line sets state 1 (plain), so a following markup line is dispatched to the plain
        // branch and shown verbatim, not parsed as markup. (Detection runs only at state -1.)
        let entries = parse_all(&format!("the copy failed\n{LINE}"));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].text, "the copy failed");
        assert_eq!(entries[0].severity, Severity::Error);
        // The markup line is shown raw - no component, no attributes - coloured by the plain
        // keyword rule (the text has no error/fail/warn, so it stays uncoloured).
        assert_eq!(entries[1].text, LINE);
        assert_eq!(entries[1].component, "");
        assert!(!entries[1].has_attributes);
        assert_eq!(entries[1].severity, Severity::Info);
    }

    #[test]
    fn the_log_text_column_hides_tabs_and_line_breaks() {
        assert_eq!(column_text("a\tb\r\nc"), "abc");
    }

    #[test]
    fn trailing_marker_only_line_is_flushed() {
        let mut acc = LineAccumulator::new();
        assert!(acc.push("<![LOG[never closed", 1).is_none());
        let flushed = acc.finish().expect("the open entry is flushed");
        assert_eq!(flushed.text, "never closed");
        assert!(!flushed.has_attributes);
    }
    #[test]
    fn a_long_line_is_cut_to_8192_with_dots() {
        // sub_140005878: `len = 0x2000`, then the last three characters become '.'.
        let long = "x".repeat(9000);
        let e = &parse_all(&long)[0];
        assert_eq!(e.text.chars().count(), 8192);
        assert!(e.text.ends_with("..."));
        assert_eq!(parse_all("short line")[0].text, "short line");
    }

    /// What a handed-over file actually looks like: the shipped sample plus every family the
    /// synthetic generator writes. Real ConfigMgr logs are never committed, so the generator is
    /// what lets the boundary cases below be tested at all.
    fn corpus() -> Vec<String> {
        let mut files = vec![include_str!("../sample.log").to_owned()];
        for kind in [
            crate::testlog::Kind::Markup,
            crate::testlog::Kind::Legacy,
            crate::testlog::Kind::Plain,
            crate::testlog::Kind::Mixed,
        ] {
            files.push(crate::testlog::build(kind, 40));
        }
        files
    }

    /// The identity of an entry, ignoring where in the file it was found: what has to survive
    /// any way the bytes are handed over.
    fn identity(e: &Entry) -> (String, String, Option<u32>, Severity) {
        (e.text.clone(), e.component.clone(), e.thread, e.severity)
    }

    #[test]
    fn cutting_a_log_at_any_point_never_panics_the_reader() {
        // A file copied out of a bundle, a disk that filled mid-write, a reader that stopped in
        // the middle of a multi-line entry: every one of those is a cut at some byte.
        for file in corpus() {
            let mut at = 0;
            while at <= file.len() {
                let end = floor_char_boundary(&file, at);
                let _ = parse_all(&file[..end]);
                at = end + 1;
            }
        }
    }

    #[test]
    fn the_same_log_reads_alike_whatever_sizes_its_bytes_arrive_in() {
        // The follow reader reads blocks, holds the tail of an unfinished line and starts again.
        // That is the same parser fed in pieces, so the pieces must add up to the whole file.
        for file in corpus() {
            let whole: Vec<_> = parse_all(&file).iter().map(identity).collect();
            let chars: Vec<char> = file.chars().collect();
            for block in [1usize, 7, 4096, 65_535, 65_536, 65_537] {
                let mut acc = LineAccumulator::new();
                let mut got = Vec::new();
                let mut partial = String::new();
                let mut lines_seen = 0usize;
                for chunk in chars.chunks(block) {
                    let mut piece = partial.clone();
                    piece.extend(chunk);
                    let mut lines: Vec<&str> = piece.split('\n').collect();
                    partial = lines.pop().unwrap_or_default().to_owned();
                    for line in lines {
                        lines_seen += 1;
                        if let Some(e) = acc.push(line.trim_end_matches('\r'), lines_seen) {
                            got.push(identity(&e));
                        }
                    }
                }
                if let Some(e) = acc.finish() {
                    got.push(identity(&e));
                }
                assert_eq!(got, whole, "{block}-byte blocks");
            }
        }
    }

    #[test]
    fn a_stream_of_nonsense_never_panics_and_never_escapes_the_line_cap() {
        // Fragments of every shape, in random orders, at a length nobody would type: the reader
        // has to answer with something or nothing, never with a panic, and a single physical line
        // may not come out longer than the cap.
        let pieces = [
            "<![LOG[",
            "]LOG]!>",
            "<![LOG[copying]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\" thread=\"2\">",
            "$$Module | 01-01-2026 01:01:01.100 computer 1 : text",
            "\"",
            "\0",
            "\u{1F600}",
            "\r\n",
            &"y".repeat(9000),
        ];
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..300 {
            let mut text = String::new();
            for _ in 0..(next(&mut state) % 6 + 1) {
                text.push_str(pieces[(next(&mut state) % pieces.len() as u64) as usize]);
                if next(&mut state).is_multiple_of(3) {
                    text.push('\n');
                }
            }
            for e in parse_all(&text) {
                if !e.text.contains('\n') {
                    assert!(
                        e.text.chars().count() <= 8192,
                        "the cap leaked: {} characters",
                        e.text.chars().count()
                    );
                }
            }
        }
    }

    /// `str::floor_char_boundary` is unstable; this is the four lines of it a test needs.
    fn floor_char_boundary(text: &str, at: usize) -> usize {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    /// xorshift64: enough disorder for a test, and the same disorder every run, so a failure
    /// reproduces instead of waiting for luck.
    fn next(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }
}
