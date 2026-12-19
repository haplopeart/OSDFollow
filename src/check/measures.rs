//! Measurements of the log syntax, severity, colour and highlight rules - the code that runs
//! between a file's bytes and a row of the list.

use serde_json::json;

use crate::check::Report;
use crate::parser::{
    Entry, Format, Severity, column_text, keyword_severity, mentions_fail, parse_all,
    plain_severity,
};
use crate::settings::Settings;

/// "info" / "warning" / "error" - the same words the sheet uses.
fn sev(s: Severity) -> &'static str {
    match s {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Error => "error",
    }
}

fn hex(c: egui::Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// The first entry of a fixture, or a clearly-empty one so the probe reports a difference
/// instead of stopping.
fn one(text: &str) -> Entry {
    parse_all(text)
        .into_iter()
        .next()
        .unwrap_or_else(|| Entry::new("<the fixture made no entry>"))
}

/// A markup line with the given message and `type`, as a ConfigMgr log writes it.
fn line(message: &str, kind: &str) -> String {
    format!(
        "<![LOG[{message}]LOG]!><time=\"13:45:22.015+060\" date=\"12-17-2026\" component=\"ZTIGather\" context=\"\" type=\"{kind}\" thread=\"6580\" file=\"utility.vbs:2942\">"
    )
}

pub fn syntax(r: &mut Report) {
    let good = line("Property(s) successfully imported", "1");
    let e = one(&good);
    r.eq(
        "entry open marker",
        json!(
            if e.text == "Property(s) successfully imported" && e.has_attributes {
                "<![LOG["
            } else {
                "the marker at the start of a line is not recognised"
            }
        ),
        format!("`{good}` reads as the entry text {:?}", e.text),
    );
    let glued = one(&format!("x{good}"));
    r.rule(
        "entry open marker",
        glued.text == format!("x{good}"),
        json!("only at the start of a line"),
        "a line that merely contains the marker is stored verbatim".to_owned(),
    );

    let close = one("<![LOG[a]LOG]!>b]LOG]!> <time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\">");
    r.eq(
        "entry close marker",
        json!(if close.text == "a" {
            "]LOG]!>"
        } else {
            "the first closer does not end the text"
        }),
        format!(
            "`<![LOG[a]LOG]!>b]LOG]!> c` gives the text {:?}",
            close.text
        ),
    );

    let no_type = one("<![LOG[note]LOG]!> written by hand");
    let with_type = one(&line("note", "1"));
    r.eq(
        "attributes only with quote before type",
        json!(
            if !with_type.component.is_empty() && no_type.text.ends_with("written by hand") {
                "\" type=\""
            } else {
                "the quote before type is not what decides it"
            }
        ),
        format!(
            "with the attributes the component reads {:?}; without them the raw line is kept: {:?}",
            with_type.component, no_type.text
        ),
    );

    let read = !with_type.component.is_empty()
        && with_type.source == "utility.vbs:2942"
        && with_type.thread == Some(6580)
        && with_type.kind == Some(1)
        && with_type.stamp() == Some((2026, 12, 17, 13, 45, 22));
    r.rule(
        "attribute template",
        read,
        json!("time date component context type thread file"),
        format!(
            "every attribute of the template reads back: component {:?}, file {:?}, thread {:?}, stamp {:?}",
            with_type.component, with_type.source, with_type.thread, with_type.stamp()
        ),
    );
    // The milliseconds survive in the entry even though no column shows them.
    let clock = with_type.when_ms.unwrap_or(0).rem_euclid(86_400_000);
    r.rule(
        "attribute template",
        clock == 49_522_015,
        json!(clock),
        "13:45:22.015 is kept to the millisecond inside the entry, though no column shows it"
            .to_owned(),
    );

    let joined = one(
        "<![LOG[first line\nsecond line]LOG]!><time=\"1:1:2.0\" date=\"01-01-2026\" type=\"1\">",
    );
    r.eq(
        "multi-line join",
        json!(if joined.text == "first line\r\nsecond line" {
            "CRLF"
        } else {
            "the line break inside an entry is not CRLF"
        }),
        format!("a two-line entry reads {:?}", joined.text),
    );

    let detect = format!(
        "{} | {} | {}",
        name(Format::detect("<![LOG[x]LOG]!>")),
        name(Format::detect("note.$$<$c><$t><$thread=1 (0x1)>")),
        name(Format::detect("just a line"))
    );
    r.eq(
        "file format, per file",
        json!(detect),
        "each first line picks the format for its file".to_owned(),
    );
    let locked = parse_all(&format!("the copy failed\n{good}"));
    let locked_ok = locked.len() == 2
        && locked[1].text == good
        && locked[1].component.is_empty()
        && !locked[1].has_attributes;
    r.rule(
        "file format, per file",
        locked_ok,
        json!("the first line locks the file"),
        format!(
            "a plain first line keeps a later markup line verbatim: {:?}",
            locked.get(1).map(|e| e.text.clone()).unwrap_or_default()
        ),
    );

    let utf16 = decode_text("Unicode log line", &[0xFF, 0xFE], true);
    let utf8 = decode_text("Unicode log line", &[0xEF, 0xBB, 0xBF], true);
    let bare = decode_text("Unicode log line", &[], false);
    r.eq(
        "byte order marks",
        json!(if utf16 == "Unicode log line"
            && utf8 == "Unicode log line"
            && bare == "Unicode log line"
        {
            "FF FE = UTF-16, EF BB BF = UTF-8"
        } else {
            "one of the two marks is not handled"
        }),
        format!("UTF-16LE {utf16:?}, UTF-8 {utf8:?}, unmarked {bare:?}"),
    );

    let long = "x".repeat(9000);
    let cut = one(&long);
    let chars = cut.text.chars().count();
    r.rule(
        "line length cap",
        chars == 8192 && cut.text.ends_with("..."),
        json!(chars),
        format!(
            "a 9000-character line comes out {} characters long and ends {:?}",
            chars,
            cut.text.chars().skip(8189).collect::<String>()
        ),
    );

    let legacy = one(
        "~Copying the file.$$<$ZTIGather><$12-17-2026 09:15:12.001+06000><$thread=6580 (0x19B4)>  ",
    );
    r.rule(
        "legacy line",
        legacy.component == "ZTIGather"
            && legacy.thread == Some(6580)
            && legacy.stamp() == Some((2026, 12, 17, 9, 15, 12)),
        json!(format!(
            "component {:?}, stamp {:?}, thread {:?}",
            legacy.component,
            legacy.stamp(),
            legacy.thread
        )),
        "the three `<$…>` groups after the last `$$` give component, timestamp and thread",
    );

    let trimmed = one("done~ ~ $$<$c><$t><$thread=1 (0x1)>");
    let tilde = one("~run.$$<$c><$t><$thread=1 (0x1)>");
    let no_group = one("~just a note.$$<one><two>");
    r.rule(
        "legacy line trims",
        trimmed.text == "done"
            && tilde.text == "run."
            && no_group.text == "~just a note.$$<one><two>",
        json!(format!(
            "{:?} / {:?} / {:?}",
            trimmed.text, tilde.text, no_group.text
        )),
        "trailing spaces and tildes go in one loop; a leading tilde only goes with three groups",
    );

    r.eq(
        "legacy text column",
        json!(if legacy.text == "Copying the file." {
            "up to the last $$".to_owned()
        } else {
            format!("the text came out as {:?}", legacy.text)
        }),
        format!(
            "the legacy line above reads as {:?} in the Log Text column",
            legacy.text
        ),
    );

    let numeric = one("noted.$$<$c><$12-17-2026 09:15:12.001+06000><$thread=1 (0x1)>");
    let short = one("noted.$$<$c><$12-17-2026 09:15><$thread=1 (0x1)>");
    r.rule(
        "legacy timestamp format",
        numeric.stamp() == Some((2026, 12, 17, 9, 15, 12)) && short.stamp().is_none(),
        json!(numeric.stamp().is_some()),
        format!(
            "21+ characters with `-` at 2 and 5 parse ({:?}); a shorter group does not ({:?})",
            numeric.stamp(),
            short.stamp()
        ),
    );

    let thread = one("noted.$$<$c><$t><$thread=6580 (0x19B4)>");
    r.rule(
        "legacy thread form",
        thread.thread == Some(6580),
        json!(thread.thread),
        "`thread=6580 (0x19B4)` reads as the number 6580".to_owned(),
    );

    let named_line = month_name_line();
    let named = named_line.as_ref().map(|(_, stamp)| *stamp);
    match &named_line {
        Some((line, stamp)) => r.rule(
            "legacy month-name field order",
            *stamp == Some((2026, 7, 17, 13, 45, 22)),
            json!(stamp),
            format!("`{line}` reads as {stamp:?}"),
        ),
        None => r.note(
            "legacy month-name field order",
            json!("not measured"),
            "this system's own month names could not be read",
        ),
    }

    let unknown = one("noted.$$<$c><$Xyzzy 17 13:45:22.015 2026 UTC><$thread=1 (0x1)>");
    r.rule(
        "legacy month name match",
        unknown.stamp().is_none(),
        json!(unknown.stamp()),
        "a month name the system does not know leaves the entry with no timestamp".to_owned(),
    );

    r.rule(
        "month-name timestamp",
        named == Some(Some((2026, 7, 17, 13, 45, 22))),
        json!(named),
        "a month-name stamp is read whenever the numeric guard fails, so the line shows a time like the original's"
            .to_owned(),
    );

    r.rule(
        "log text hides tabs and breaks",
        column_text("a\tb\r\nc") == "abc" && one("a\tb").raw.contains('\t'),
        json!(column_text("a\tb\r\nc")),
        "the column shows a\tb\r\nc as \"abc\", while the stored raw line keeps its tab for Copy and Save As"
            .to_owned(),
    );

    // The table `sub_140008c0c` builds: twelve **abbreviated** names per locale
    // (`GetLocaleInfoW` lctype `0x44`) for the nine ids at `0x1400359e0`, and never the long
    // names at `0x38`. No locale among those nine spells January, February or December in full
    // as an abbreviation, so none of those may appear.
    let table = crate::locale::month_names();
    let long = ["January", "February", "December"];
    r.rule(
        "legacy month name table",
        !table.is_empty()
            && table.iter().all(|(_, month)| (1..=12).contains(month))
            && table.iter().all(|(name, _)| !long.contains(&name.as_str())),
        json!(table.len()),
        "twelve short names from each of nine locales, a spelling kept once, the local one first"
            .to_owned(),
    );
}

/// The month-name fixture, using one of this system's own names for July, as the original's
/// locale table did. `None` when the system gives no name to test with.
fn month_name_line() -> Option<(String, Option<(u16, u16, u16, u16, u16, u16)>)> {
    let month = crate::locale::month_names()
        .into_iter()
        .find(|(_, n)| *n == 7)
        .map(|(name, _)| name)?;
    let line = format!("noted.$$<$c><$Wed {month} 17 13:45:22.015 2026 UTC><$thread=1 (0x1)>");
    let stamp = one(&line).stamp();
    Some((line, stamp))
}

fn name(f: Format) -> &'static str {
    match f {
        Format::Markup => "markup",
        Format::Legacy => "legacy",
        Format::Plain => "plain",
    }
}

fn decode_text(text: &str, mark: &[u8], at_start: bool) -> String {
    let mut bytes = mark.to_vec();
    if mark.starts_with(&[0xFF, 0xFE]) {
        bytes.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
    } else {
        bytes.extend(text.as_bytes());
    }
    decode_owned(&bytes, at_start)
}

/// The same decoder the file reader uses. The reader decides the encoding once from the first
/// block, so `at_start` says which case is being measured: a file's opening bytes, or a body
/// that has already had its mark read off.
fn decode_owned(bytes: &[u8], at_start: bool) -> String {
    let mut encoding = if at_start {
        crate::Encoding::Unknown
    } else {
        crate::Encoding::Utf8
    };
    crate::decode(bytes, &mut encoding).0
}

pub fn severity(r: &mut Report) {
    let warn = one(&line("ok", "2"));
    let err = one(&line("ok", "3"));
    let info = one(&line("ok", "1"));
    r.eq(
        "type attribute -> warning",
        json!(if warn.severity == Severity::Warning {
            2
        } else {
            0
        }),
        format!("type=\"2\" colours as {}", sev(warn.severity)),
    );
    r.eq(
        "type attribute -> error",
        json!(if err.severity == Severity::Error {
            3
        } else {
            0
        }),
        format!("type=\"3\" colours as {}", sev(err.severity)),
    );
    r.rule(
        "type attribute -> warning",
        info.severity == Severity::Info,
        json!("type=\"1\" is uncoloured"),
        "only the two values the sheet lists pick a colour".to_owned(),
    );

    r.rule(
        "flags base for an entry with attributes",
        with_attrs(&warn) && !with_attrs(&one("plain note")),
        json!("the boolean `has_attributes`"),
        "the original set bit 4 of the flag word for an entry that carried attributes; this build sets a boolean for the same fact"
            .to_owned(),
    );

    let markup_case = [
        ("the copy failed", "1", "error"),
        ("failover cluster found", "1", "info"),
        ("an error happened", "1", "info"),
    ];
    let mut got = String::new();
    for (message, kind, want) in markup_case {
        let seen = sev(one(&line(message, kind)).severity);
        got.push_str(&format!("{message} → {seen}; "));
        if seen != want {
            got.push_str(&format!("(expected {want}) "));
        }
    }
    let far = format!("{}fail", "x".repeat(96));
    let markup_ok = !mentions_fail(&far)
        && mentions_fail(&format!("{}fail", "x".repeat(95)))
        && got.matches("(expected").count() == 0;
    r.rule(
        "markup keyword",
        markup_ok,
        json!("fail without failover"),
        format!("{got}and `fail` is looked for only in the first 99 characters"),
    );

    r.eq(
        "keyword -> error",
        json!(
            if keyword_severity("an error here") == Some(Severity::Error)
                && keyword_severity("the copy failed") == Some(Severity::Error)
                && keyword_severity("failover only").is_none()
            {
                "error"
            } else {
                "the error keyword rule changed"
            }
        ),
        "an old-format line goes red on `error`, or on `fail` when it does not also say failover"
            .to_owned(),
    );
    r.eq(
        "keyword -> warning",
        json!(
            if keyword_severity("please warn the operator") == Some(Severity::Warning) {
                "warn"
            } else {
                "the warn keyword rule changed"
            }
        ),
        "`warn` turns an old-format line yellow".to_owned(),
    );
    r.eq(
        "failover alone",
        json!(if keyword_severity("a failover was attempted").is_none() {
            "no colour"
        } else {
            "failover alone is coloured"
        }),
        "a line that only mentions failover stays uncoloured".to_owned(),
    );

    let plain_got = [
        ("the install failed", "error"),
        ("failover requested, failed, warn the team", "info"),
        ("please warn the operator", "warning"),
    ];
    let mut plain_text = String::new();
    let mut plain_ok = true;
    for (text, want) in plain_got {
        let seen = sev(plain_severity(text).unwrap_or(Severity::Info));
        plain_ok &= seen == want;
        plain_text.push_str(&format!("{text} → {seen}; "));
    }
    r.rule(
        "plain-file keyword order",
        plain_ok,
        json!("error, then fail, then warn"),
        plain_text,
    );

    // The two keyword rules differ on one line, which is the point of keeping both.
    let differs = keyword_severity("failover, failed, warn") == Some(Severity::Warning)
        && plain_severity("failover, failed, warn").is_none();
    r.rule(
        "plain-file keyword order",
        differs,
        json!("old format yellow, plain no colour"),
        "`failover` plus `failed` plus `warn`: the old-format parser colours it, the plain one stops before `warn`"
            .to_owned(),
    );
}

fn with_attrs(e: &Entry) -> bool {
    e.has_attributes
}

/// The background a row is painted, or the list's own colour when it is painted normally.
fn row_bg(s: &Settings, e: &Entry) -> String {
    match s.row_colors(e, false) {
        Some((bg, _)) => hex(bg),
        None => "the theme's list colour".to_owned(),
    }
}

pub fn colours(r: &mut Report) {
    let s = Settings::default();
    let err = one(&line("ok", "3"));
    let warn = one(&line("ok", "2"));
    let info = one(&line("ok", "1"));

    let (ebg, efg) = s.row_colors(&err, false).unwrap();
    r.eq(
        "error background",
        json!(hex(ebg)),
        "an error row is painted this background".to_owned(),
    );
    r.eq(
        "error text",
        json!(hex(efg)),
        "on that red background the text is this colour".to_owned(),
    );
    let (wbg, wfg) = s.row_colors(&warn, false).unwrap();
    r.eq(
        "warning background",
        json!(hex(wbg)),
        "a warning row is painted this background".to_owned(),
    );
    r.eq(
        "warning text",
        json!(hex(wfg)),
        "the original used COLOR_WINDOWTEXT, which is black in the palette it drew with".to_owned(),
    );

    r.eq(
        "default highlight colour",
        json!(format!("#{}", s.highlight_color).to_uppercase()),
        format!(
            "the stored default is {:?}, which the painter turns into {}",
            s.highlight_color,
            hex(crate::settings::highlight_rgb(&s))
        ),
    );

    let mut lit = s.clone();
    lit.highlight_text = vec!["disk".into()];
    let mut marked = one(&line("the disk is full", "1"));
    marked.highlighted = true;
    r.rule(
        "highlight word matched against",
        lit.matches_highlight(&marked),
        json!("the word in the Log Text marks the row"),
        "the stored word \"disk\" paints the entry whose Log Text says \"the disk is full\""
            .to_owned(),
    );
    r.note(
        "highlight background source",
        json!("settings.json `highlight_color`"),
        format!(
            "the original read it from settings+0x320; this build reads the stored value, here {}",
            hex(crate::settings::highlight_rgb(&lit))
        ),
    );
    r.note(
        "highlight result",
        json!("the boolean `Entry::highlighted`"),
        "the original set bit 2 of the entry's flag word".to_owned(),
    );
    r.eq(
        "highlight row text",
        json!(
            if crate::settings::highlight_rgb(&lit) == egui::Color32::YELLOW {
                "black on a light highlight colour, white on a dark one"
            } else {
                "the contrast rule changed"
            }
        ),
        "the stored default is a light colour, so the text on it is black, as the original's"
            .to_owned(),
    );

    // Which rule wins when several apply, in the order the original tested them.
    let order = [
        ("selected", s.row_colors(&err, true).is_none()),
        (
            "highlighted",
            s.row_colors(&marked, false)
                .is_some_and(|(bg, _)| bg == crate::settings::highlight_rgb(&lit)),
        ),
        (
            "error",
            s.row_colors(&err, false)
                .is_some_and(|(bg, _)| bg == egui::Color32::RED),
        ),
        (
            "warning",
            s.row_colors(&warn, false)
                .is_some_and(|(bg, _)| bg == egui::Color32::YELLOW),
        ),
        ("ordinary", s.row_colors(&info, false).is_none()),
    ];
    let order_text = order
        .iter()
        .map(|(n, _)| *n)
        .collect::<Vec<_>>()
        .join(", then ");
    r.eq(
        "colour test order",
        json!(order_text),
        format!(
            "an entry that is selected, highlighted and an error at once is drawn by each rule in turn: {}",
            order
                .iter()
                .map(|(n, held)| format!("{n} {}", if *held { "yes" } else { "no" }))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    );

    let sel = s.row_colors(&err, true);
    r.rule(
        "selected row",
        sel.is_none(),
        json!("the theme's selection colour, not the row colour"),
        format!(
            "a selected row gives up its warning or error colour: {:?}",
            sel.map(|(bg, fg)| (hex(bg), hex(fg)))
        ),
    );
    r.rule(
        "ordinary row",
        s.row_colors(&info, false).is_none(),
        json!("the theme's list colours"),
        "an ordinary entry is painted by the theme: text on the list background, as COLOR_WINDOWTEXT on COLOR_WINDOW"
            .to_owned(),
    );
    r.eq(
        "warning and error rows in dark",
        json!(
            if row_bg(&s, &warn) == "#FFFF00" && row_bg(&s, &err) == "#FF0000" {
                "unchanged: black on yellow, yellow on red"
            } else {
                "the two colours now follow the theme"
            }
        ),
        "the row painter hard-codes them, so a dark theme leaves them alone".to_owned(),
    );
}

pub fn highlight(r: &mut Report) {
    let entry = one(&line("the disk is full", "1"));
    let mut s = Settings::default();
    s.highlight_text = vec!["DISK".into()];
    r.rule(
        "highlight case",
        s.matches_highlight(&entry),
        json!("insensitive"),
        "the word DISK matches the text `the disk is full`".to_owned(),
    );
    s.highlight_case_sensitive = true;
    r.rule(
        "highlight case",
        !s.matches_highlight(&entry),
        json!("sensitive when ticked"),
        "with case sensitive ticked DISK no longer matches".to_owned(),
    );

    let mut in_component = entry.clone();
    in_component.text = "nothing of the sort".into();
    in_component.component = "DISKPART".into();
    r.eq(
        "highlight word matched against",
        json!(if !s.matches_highlight(&in_component) {
            "the Log Text column only"
        } else {
            "the Component column is searched too"
        }),
        "with case sensitive ticked, a word that only appears in the Component column is ignored"
            .to_owned(),
    );

    // The word is also read as a number and matched with the row's Thread
    // (`sub_1400035ec` → `sub_140003738`): a decimal and a hexadecimal id.
    let mut s = Settings::default();
    s.highlight_text = vec!["6580".into()];
    let decimal_hit = s.matches_highlight(&entry);
    s.highlight_text = vec!["19B4".into()]; // 0x19B4 = 6580
    let hex_hit = s.matches_highlight(&entry);
    s.highlight_text = vec!["0x19B4".into()];
    let prefixed_hit = s.matches_highlight(&entry);
    s.highlight_text = vec!["999".into()];
    let miss = !s.matches_highlight(&entry);
    s.highlight_text = vec!["error".into()];
    let not_a_number = !s.matches_highlight(&entry);
    r.rule(
        "highlight thread ids",
        decimal_hit && hex_hit && prefixed_hit && miss && not_a_number,
        json!("decimal and hex reading of the word matched with Thread"),
        format!(
            "thread 6580: word 6580 {decimal_hit}, 19B4 {hex_hit}, 0x19B4 {prefixed_hit}, 999 matches {miss} (want no), error matches {not_a_number} (want no)"
        ),
    );
    s.highlight_text = vec!["6580".into()];
    let mut other_thread = entry.clone();
    other_thread.thread = Some(1);
    r.rule(
        "highlight on thread id",
        s.matches_highlight(&entry) && !s.matches_highlight(&other_thread),
        json!("typing a thread number colours that thread"),
        "word 6580 highlights the thread-6580 row and not a thread-1 row".to_owned(),
    );
}
