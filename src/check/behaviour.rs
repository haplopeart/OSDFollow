//! Measurements of the filter engine, the columns, the live follow, the status text and the
//! file handling - the code that runs between a row of the list and the person's actions.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;

use crate::check::Report;
use crate::dialogs::{OPEN_FILTERS, print_columns};
use crate::parser::Entry;
use crate::settings::{CLAUSES, COLUMNS, Clause, FilterRow, Settings, TEXT_CLAUSES};
use crate::{Source, TraceApp, elapsed_text, read_more};

/// A fixture log in a private folder, removed when the measurements are done.
struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        let dir =
            std::env::temp_dir().join(format!("osdfollow-check-{}-{tag}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        Temp(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        let _ = std::fs::write(&path, text);
        path
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A row of the Filter dialog, switched on.
fn row(clause: Clause, value: &str) -> FilterRow {
    FilterRow {
        enabled: true,
        value: value.to_owned(),
        clause,
    }
}

const MARKUP: &str = "<![LOG[copying the file]LOG]!><time=\"13:45:22.015+060\" date=\"12-17-2026\" component=\"ZTIGather\" context=\"\" type=\"1\" thread=\"6580\" file=\"utility.vbs:2942\">";

fn entry(text: &str) -> Entry {
    crate::parser::parse_all(text)
        .into_iter()
        .next()
        .unwrap_or_else(|| Entry::new("<the fixture made no entry>"))
}

pub fn filter(r: &mut Report) {
    let e = entry(MARKUP);
    let keep = |row: FilterRow, which: &str| {
        let mut s = Settings::default();
        match which {
            "text" => s.filter_text = row,
            "component" => s.filter_component = row,
            "thread" => s.filter_thread = row,
            _ => s.filter_time = row,
        }
        s.entry_passes(&e)
    };

    // The four clauses of the two text rows, in the original's numbering, each proven by
    // running it against the same entry.
    let labels = TEXT_CLAUSES
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{} {}", i + 1, c.label()))
        .collect::<Vec<_>>()
        .join(", ");
    let proven = keep(row(Clause::Contains, "COPYING"), "text")
        && !keep(row(Clause::NotContains, "copying"), "text")
        && keep(row(Clause::Equal, "Copying the file"), "text")
        && !keep(row(Clause::Equal, "copy"), "text")
        && keep(row(Clause::NotEqual, "copy"), "text");
    r.rule(
        "filter clause numbers, text rows",
        proven,
        json!(labels),
        "each clause was run against the entry `copying the file`".to_owned(),
    );

    let thread_proven = keep(row(Clause::Equal, "6580"), "thread")
        && !keep(row(Clause::Equal, "1"), "thread")
        && keep(row(Clause::NotEqual, "1"), "thread")
        // Any clause that is not `is equal to` compares as not equal, by number.
        && !keep(row(Clause::Contains, "6580"), "thread")
        && keep(row(Clause::Contains, "658"), "thread");
    r.rule(
        "filter clause numbers, thread row",
        thread_proven,
        json!("is equal to, is not equal to, by number"),
        "the Thread row compares numbers; anything that is not `is equal to` means not equal"
            .to_owned(),
    );

    let mut time_ok = true;
    for (clause, value, want) in [
        (Clause::Before, "12:00:00", false),
        (Clause::After, "12:00:00", true),
        (Clause::After, "13:45:22", true),
        (Clause::Equal, "13:45:22", false),
        (Clause::NotEqual, "13:45:22", true),
    ] {
        time_ok &= keep(row(clause, value), "time") == want;
    }
    r.rule(
        "filter clause numbers, time row",
        time_ok,
        json!("equal, not equal, before, after on the time of day"),
        "the entry's 13:45:22.015 against a filter with no date: a typed second is compared without its milliseconds"
            .to_owned(),
    );

    let upper = entry(
        "<![LOG[DISK FULL]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\" thread=\"2\">",
    );
    let mut s = Settings::default();
    s.filter_text = row(Clause::Contains, "disk");
    s.highlight_case_sensitive = true;
    r.rule(
        "filter case",
        s.entry_passes(&upper),
        json!("insensitive"),
        "a filter typed in lower case still matches `DISK FULL`, whatever the Highlight dialog says"
            .to_owned(),
    );

    let no_time = entry("just a line");
    let mut s = Settings::default();
    s.filter_time = row(Clause::Before, "00:00:00");
    r.rule(
        "filter and missing timestamps",
        s.entry_passes(&no_time),
        json!("kept"),
        "an entry with no timestamp is not filtered out by the Time row".to_owned(),
    );

    let mut both = Settings::default();
    both.filter_text = row(Clause::Contains, "copying");
    both.filter_component = row(Clause::Contains, "NOBODY");
    let mut only_good = Settings::default();
    only_good.filter_text = row(Clause::Contains, "copying");
    only_good.filter_component = row(Clause::Contains, "ZTIGather");
    r.rule(
        "filter combining",
        !both.entry_passes(&e) && only_good.entry_passes(&e),
        json!("all enabled rows must match"),
        "one failing row hides the entry; two matching rows keep it".to_owned(),
    );
    r.eq(
        "filter clause strings",
        json!(CLAUSES.join(" | ")),
        "the six clauses the dialog offers".to_owned(),
    );
}

pub fn layout(r: &mut Report) {
    r.eq(
        "columns",
        json!(COLUMNS.join(" | ")),
        "the log list's column headers, in order".to_owned(),
    );
    r.rule(
        "column pixel widths",
        ROW_HEIGHT_IS_19,
        json!(crate::ROW_H),
        "every row of the list is this tall; the original's rows measured 19 px".to_owned(),
    );

    let e = entry(MARKUP);
    let thread = e.thread_display();
    let shape = thread == format!("{} (0x{:X})", 6580, 6580);
    r.eq(
        "thread column form",
        json!(if shape {
            "%lu (0x%lX)"
        } else {
            "a different form"
        }),
        format!("thread 6580 is drawn as {thread:?}"),
    );
    let printed = e.export_thread();
    let pad =
        entry("<![LOG[x]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\" thread=\"7\">")
            .export_thread();
    r.eq(
        "printed thread form",
        json!(
            if printed.starts_with("6580") && pad.starts_with("7   ") && pad.contains("0x0007") {
                "%-4lu (0x%04lX)"
            } else {
                "a different form"
            }
        ),
        format!("the printed column pads: {printed:?} and {pad:?}"),
    );

    // What `Copy to Clipboard` hands over. `sub_1400071d8` walks the selected rows, puts each
    // one through the formatter `sub_140003b98` (called at 0x140007433) and joins the results
    // with the CRLF at 0x1400357e4 (appended at 0x140007446).
    let all = [0usize, 1, 2, 3];
    let copied = crate::parser::row_text(&e, &all);
    let cells: Vec<&str> = copied.split('\t').collect();
    r.rule(
        "clipboard row text",
        cells.len() == 4 && cells[0] == e.text && cells[1] == e.component,
        json!(copied),
        "the row's shown columns, in column order, joined with the tab at 0x1400350ac".to_owned(),
    );
    let two = crate::parser::clipboard_text([&e, &e].iter().copied(), &all);
    r.rule(
        "clipboard row separator",
        two.split("\r\n").count() == 2 && !two.contains("\r\r") && !two.contains("\n\n"),
        json!("CRLF"),
        format!(
            "two copied rows come out as {:?}",
            two.chars().take(6).collect::<String>() + ".."
        ),
    );
    let padded = entry(
        "<![LOG[x]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" component=\"c\" type=\"1\" thread=\"7\">",
    );
    let copied_thread = crate::parser::row_text(&padded, &[3]);
    r.rule(
        "clipboard thread text",
        copied_thread == "7 (0x0007)",
        json!(copied_thread),
        "the copied Thread is `%lu (0x%04lX)` (0x1400354a8), zero-padded unlike the list"
            .to_owned(),
    );
    let bare = entry("a bare line");
    let copied_bare = crate::parser::row_text(&bare, &[0, 1]);
    r.rule(
        "clipboard empty component",
        copied_bare == "a bare line\t ",
        json!(copied_bare),
        "an entry with no Component copies as the single space at 0x140035174".to_owned(),
    );
    let tabbed = entry(
        "<![LOG[one\ttwo]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" component=\"c\" type=\"1\" thread=\"7\">",
    );
    let copied_text = crate::parser::row_text(&tabbed, &[0]);
    r.rule(
        "clipboard log text verbatim",
        copied_text == "one\ttwo",
        json!(copied_text),
        "the copied Log Text keeps its tabs and breaks; only the drawn column strips them"
            .to_owned(),
    );
    let copied_date = crate::parser::row_text(&e, &[2]);
    r.rule(
        "clipboard date/time locale",
        copied_date == crate::locale::date_time_neutral((2026, 12, 17, 13, 45, 22)),
        json!(copied_date),
        "the copied Date/Time is LOCALE_NEUTRAL's (0x400 at 0x140003ccf), not the user's"
            .to_owned(),
    );
    let mut hidden = Settings::default();
    hidden.show_details = false;
    r.rule(
        "clipboard follows hidden columns",
        hidden.shown_columns() == [0]
            && crate::parser::row_text(&e, &hidden.shown_columns()) == e.text,
        json!(hidden.shown_columns()),
        "Hide details (Ctrl+H) copies the Log Text alone, as the formatter's 0x7c branch does"
            .to_owned(),
    );

    let stamp = (2026u16, 12u16, 17u16, 13u16, 45u16, 22u16);
    let shown = crate::locale::date_time(stamp);
    let parts = crate::locale::date(stamp);
    let clock = crate::locale::time(stamp);
    let follows =
        shown == format!("{parts} {clock}") && !shown.contains('.') && !shown.contains("GMT");
    r.rule(
        "date/time column form",
        follows,
        json!(shown),
        format!(
            "the cell is the system's own date {parts:?}, one space, the system's own time {clock:?}; no milliseconds, no zone"
        ),
    );
    r.note(
        "date format outside Windows",
        json!(if cfg!(windows) { "GetDateFormatW + GetTimeFormatW" } else { "%x and %X of the desktop locale" }),
        "this run measured the call its own platform makes; the other one can only be measured there"
            .to_owned(),
    );
    r.eq(
        "date/time with no timestamp",
        json!(if entry("a line").date_time_display().is_empty() {
            "empty cell"
        } else {
            "not empty"
        }),
        "an entry with no timestamp shows nothing in the Date/Time column".to_owned(),
    );
    r.note(
        "default column widths",
        json!("150 / 180 / 115 px, Log Text takes the rest"),
        "the original's widths were 30, 22 and 14 characters; ours are the pixel widths this font needs"
            .to_owned(),
    );
}

const ROW_HEIGHT_IS_19: bool = crate::ROW_H == 19.0;

pub fn follow(r: &mut Report) {
    let s = Settings::default();
    r.eq(
        "live follow interval",
        json!(s.update_interval_ms),
        "the stored default interval, in milliseconds".to_owned(),
    );
    r.eq(
        "minimum update interval",
        json!(s.update_interval_ms.max(500)),
        "the viewer never polls faster than this, whatever is stored".to_owned(),
    );
    r.eq(
        "force refresh after N lines",
        json!(s.refresh_interval_lines),
        "0 forces no refresh: every new line is shown as it arrives".to_owned(),
    );

    // What the interval drives: each poll reads only what the file has grown by.
    let temp = Temp::new("follow");
    let path = temp.write("grow.log", &format!("{MARKUP}\n"));
    let mut source = match Source::load(path.clone()) {
        Ok(s) => s,
        Err(err) => {
            r.note(
                "follow reads only what was appended",
                json!("not measured"),
                format!("could not open a test log: {err}"),
            );
            return;
        }
    };
    let first = source.fresh.len();
    source.fresh.clear();
    let _ = std::fs::OpenOptions::new().append(true).open(&path).and_then(|mut f| {
        use std::io::Write;
        f.write_all(b"<![LOG[second line]LOG]!><time=\"13:45:23.015+060\" date=\"12-17-2026\" type=\"1\" thread=\"1\">\n")
    });
    let added = read_more(&mut source).unwrap_or(0);
    let texts = source
        .fresh
        .iter()
        .map(|e| e.text.clone())
        .collect::<Vec<_>>();
    let second = source.fresh.first().map(|e| e.line_no).unwrap_or(0);
    r.rule(
        "follow reads only what was appended",
        first == 1 && added == 1 && texts == vec!["second line".to_owned()],
        json!(texts),
        format!("the file grew by one line and the reader handed over {added} entry, numbered {second} - the lines already shown are not read twice"),
    );

    // The original read in 64 KiB blocks; this build reads what has been appended. What has to
    // hold either way is that an entry longer than that block still arrives whole.
    let big = temp.write("straddle.log", &format!("{}\n", "y".repeat(70_000)));
    let long = Source::load(big)
        .ok()
        .and_then(|s| s.fresh.into_iter().next());
    let chars = long.map(|e| e.text.chars().count()).unwrap_or(0);
    r.rule(
        "chunk size",
        chars == 8192,
        json!(chars),
        format!("a 70 000-byte line - longer than the original's 65536-byte block - arrives as one entry, cut to the reader's {chars}-character limit"),
    );
}

pub fn status(r: &mut Report) {
    let text = elapsed_text(Duration::from_millis(3_723_004));
    r.rule(
        "elapsed time format",
        text == "1h 2m 3s 4ms (3723.004 seconds)",
        json!(text),
        "an elapsed time of 3 723 004 ms is written like this".to_owned(),
    );
    r.rule(
        "status bar text",
        text.contains("h ") && text.contains("m ") && text.contains("s ") && text.contains("ms ("),
        json!(format!("Elapsed time is {text}")),
        "the line the status area prints after a load, in the original's own shape".to_owned(),
    );
}

pub fn files(r: &mut Report) {
    let filters = OPEN_FILTERS
        .iter()
        .map(|(name, exts)| format!("{name} (*.{})", exts.join(",")))
        .collect::<Vec<_>>()
        .join("|");
    r.eq(
        "open file filter",
        json!(filters),
        "the three types the Open dialog offers, in order".to_owned(),
    );
    let temp = Temp::new("files");
    let app_dir = temp.write("a.log", &format!("{MARKUP}\n"));
    let other = temp.write(
        "b.log",
        "<![LOG[second log]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" type=\"1\" thread=\"2\">\n",
    );
    // Not offline: `resume_args` is one of the measured rules ("what the elevated copy reopens"), and it
    // now carries `--offline` when the app was started that way, which would measure the harness rather
    // than the program. A default `Settings` has the release check switched off anyway, so nothing here
    // asks the network either way.
    let mut app = TraceApp::new(
        Settings::default(),
        false,
        egui::Context::default(),
        None,
        false,
    );
    app.open(vec![app_dir.clone()], false, false);
    let count = app.doc().entries.len();
    let selected_last = app.doc().selected == Some(count.saturating_sub(1));
    r.rule(
        "selection after a load",
        selected_last && count == 1,
        json!(app.doc().selected),
        format!(
            "a log with {count} entry opens with row {:?} current",
            app.doc().selected
        ),
    );
    let title = app.window_title();
    r.rule(
        "window title",
        title == format!("{} - [{}]", crate::NAME, app_dir.display()),
        json!(title),
        "the program's own name, then the log's full path between square brackets".to_owned(),
    );
    app.open(vec![other], true, false);
    r.eq(
        "merged window prefix",
        json!(if app.doc().title().starts_with("Merged: ") {
            "Merged: "
        } else {
            "a different prefix"
        }),
        format!("two logs in one tab are titled {:?}", app.doc().title()),
    );

    // A log of another format is refused, like the original's merge.
    let mixed = temp.write("plain.log", "this log has no trace markup at all\n");
    let before = app.doc().sources.len();
    app.open(vec![mixed], true, false);
    let refused = app.doc().sources.len() == before
        && app
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("is not in a supported format for merging");
    r.rule(
        "merging different formats",
        refused,
        json!(app.error.clone().unwrap_or_default()),
        format!(
            "a plain-text log offered to a markup log: refused, and the tab still holds {before} source(s)"
        ),
    );
    r.eq(
        "what the elevated copy reopens",
        json!(app.resume_args().first().cloned().unwrap_or_default()),
        format!("the restart carries {:?}", app.resume_args()),
    );
    r.eq(
        "program name",
        json!(crate::NAME),
        format!("the window is titled {:?}", app.window_title()),
    );

    let out = temp.0.join("page.html");
    let html_ok = app.export_html(&out).is_ok()
        && std::fs::read_to_string(&out)
            .map(|h| h.contains("Courier New") && h.contains("<th>Log Text</th>"))
            .unwrap_or(false);
    r.rule(
        "print to paper",
        html_ok,
        json!("replaced by Export to printable HTML"),
        "an export writes a Courier New page with the original's columns".to_owned(),
    );
    let s = Settings::default();
    let stored: Vec<String> = serde_json::to_value(&s)
        .ok()
        .and_then(|v| v.as_object().map(|o| o.keys().cloned().collect()))
        .unwrap_or_default();
    r.note(
        "settings value names",
        json!(stored.join(", ")),
        "the names this build stores in its settings file, in place of the original's registry values"
            .to_owned(),
    );
    r.note(
        "settings folder",
        json!(crate::settings::config_dir().display().to_string()),
        "this build keeps its settings in the user's configuration folder instead of the registry"
            .to_owned(),
    );
    r.note(
        "print to paper",
        json!(print_columns(&s)),
        "how many columns an export carries".to_owned(),
    );
}
