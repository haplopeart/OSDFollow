//! Synthetic logs: `--make-test-log out.log` writes the shapes and edge cases this rebuild has to
//! survive, so a comparison run, a fuzz seed or a scale test can be reproduced without someone
//! sending us a real ConfigMgr log full of hostnames and site codes.
//!
//! Every shape here comes from `MECHANICS.md` or `sample.log`, and the round-trip test at the bottom
//! feeds the output straight back through `parser::parse_all`, so a generator that stops matching
//! the parser fails a test instead of quietly producing useless files.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Which lines to emit. A file's format is fixed by its FIRST line, so `Mixed` has to start with a
/// markup line or the whole file would read as plain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Markup,
    Legacy,
    Plain,
    Mixed,
}

impl Kind {
    pub fn parse(word: &str) -> Option<Kind> {
        match word.to_ascii_lowercase().as_str() {
            "markup" => Some(Kind::Markup),
            "legacy" => Some(Kind::Legacy),
            "plain" => Some(Kind::Plain),
            "mixed" => Some(Kind::Mixed),
            _ => None,
        }
    }
}

/// Text, severity and component rotate through these, so a file of any length still shows the
/// keyword colours the original's rules describe.
const MESSAGES: &[(&str, u32)] = &[
    (" gathered 128 properties", 1),
    ("Starting the task sequence engine", 1),
    (
        "The following warning was returned by WMI: 8021 - invalid class",
        2,
    ),
    (
        "Unable to determine the role of this computer. This is probably not a failure.",
        1,
    ),
    (
        "Could not connect to the distribution point: the connection failed",
        3,
    ),
    ("Failover cluster lookup succeeded, 0 clusters found", 1),
    ("Copying the package to the cache", 1),
    ("Access is denied reading the source directory", 3),
    ("A warning that only says warn", 2),
    ("Exit code = 0", 1),
];

const COMPONENTS: &[&str] = &["TSManager", "ZTIGather", "LSUSSClient", "LDISM", "Viewer"];
const FILES: &[&str] = &[
    "tsmanager.exe",
    "gather.vbs:118",
    "main.rs:1",
    "ldism.exe",
    "test.log:8",
];
const THREADS: &[u32] = &[4012, 5188, 6580, 7724];

/// One markup entry, in the shape `sample.log` uses: text inside the markers, attributes after.
fn markup(out: &mut String, text: &str, kind: u32, i: usize) {
    let _ = writeln!(
        out,
        "<![LOG[{text}]LOG]!><time=\"{h:02}:{m:02}:{s:02}.{ms:03}+000\" date=\"{mo:02}-{d:02}-{y}\" \
         component=\"{c}\" context=\"\" type=\"{kind}\" thread=\"{t}\" file=\"{f}:{n}\">",
        h = (i / 3600) % 24,
        m = (i / 60) % 60,
        s = i % 60,
        ms = (i * 37) % 1000,
        y = 2026,
        mo = 12,
        d = 17 + i % 8,
        c = COMPONENTS[i % COMPONENTS.len()],
        t = THREADS[i % THREADS.len()],
        f = FILES[i % FILES.len()],
        n = 100 + i,
    );
}

/// One old-format line: text, then `$$` and three `<.>` groups. Values start two characters past
/// the `<`, which is why every group here begins with `$`.
fn legacy(out: &mut String, text: &str, i: usize) {
    let t = THREADS[i % THREADS.len()];
    let _ = writeln!(
        out,
        "{text}$$<${c}><${mo:02}-{d:02}-{y} {h:02}:{m:02}:{s:02}.{ms:03}+00000><$thread={t} (0x{t:X})>",
        c = COMPONENTS[i % COMPONENTS.len()],
        mo = 12,
        d = 17 + i % 8,
        y = 2026,
        h = (i / 3600) % 24,
        m = (i / 60) % 60,
        s = i % 60,
        ms = (i * 53) % 1000,
    );
}

/// The edge cases, in the order that keeps them in the first screenful of a short file.
fn edge_cases(out: &mut String, kind: Kind) {
    match kind {
        Kind::Markup | Kind::Mixed => {
            // No `" type="` after the closing marker: the raw line IS the entry.
            out.push_str("<![LOG[A markup entry with no attributes at all]LOG]!>\n");
            // The reader caps a line at 8192 characters and makes the last three dots. It is the
            // raw line that is capped, so this is a plain line and not one inside the markers.
            out.push_str(&"x".repeat(9000));
            out.push('\n');
            // Spans two lines; the reader joins them with CRLF.
            out.push_str("<![LOG[This entry is spread over two lines\nand the second part ends here]LOG]!><time=\"09:15:09.010+000\" date=\"12-17-2026\" component=\"MultiLine\" context=\"\" type=\"1\" thread=\"4012\" file=\"test.log:8\">\n");
            // A tab and a `<` in the text: the log column turns the tab into a space.
            markup(out, "Tab\there and a < bracket", 1, 2);
            // fail without failover reads as an error, failover alone gets no colour at all.
            markup(out, "The install failed for a reason", 1, 3);
            markup(out, "Failover cluster lookup succeeded", 1, 4);
        }
        Kind::Legacy => {
            // One leading `~` is dropped; trailing spaces and `~` go in any order.
            let _ = writeln!(
                out,
                "~Dropped tilde.$$<$Viewer><$12-17-2026 09:15:12.001+00000><$thread=6580 (0x19B4)>  ~ "
            );
            // Fewer than three groups: the whole line is the text, no attributes.
            out.push_str("A legacy line with only one group.$$<$Viewer>\n");
        }
        Kind::Plain => {
            // Plain files test error, then fail (fail plus failover gets no colour at all), then warn.
            out.push_str("An error in a plain file\n");
            out.push_str("This failed, and there is a failover path too\n");
            out.push_str("Only a warn here\n");
        }
    }
    // A line holding only the closing marker exercises the flush at end of input.
    out.push_str("]LOG]!>\n");
}

/// Builds the whole file. `lines` counts generated entries, on top of the fixed edge cases.
pub fn build(kind: Kind, lines: usize) -> String {
    let mut out = String::new();
    // The first line fixes the format, so it is never one of the odd shapes.
    match kind {
        Kind::Markup | Kind::Mixed => markup(&mut out, "OSDFollow started", 1, 0),
        Kind::Legacy => legacy(&mut out, "OSDFollow started", 0),
        Kind::Plain => out.push_str("OSDFollow started\n"),
    }
    edge_cases(&mut out, kind);
    for i in 0..lines {
        let (text, severity) = MESSAGES[i % MESSAGES.len()];
        let component = COMPONENTS[i % COMPONENTS.len()];
        match kind {
            Kind::Markup => markup(&mut out, &format!("{component}{text}"), severity, i),
            Kind::Legacy => legacy(&mut out, &format!("{component}{text}"), i),
            Kind::Plain => {
                let _ = writeln!(&mut out, "{component}{text}");
            }
            Kind::Mixed => match i % 3 {
                0 => markup(&mut out, &format!("{component}{text}"), severity, i),
                1 => legacy(&mut out, &format!("{component}{text}"), i),
                _ => {
                    let _ = writeln!(&mut out, "{component}{text}");
                }
            },
        }
    }
    out
}

/// Writes the file, UTF-8 or UTF-16LE with a BOM, which is the other shape the reader sniffs.
pub fn write(path: &Path, kind: Kind, lines: usize, utf16: bool) -> i32 {
    let text = build(kind, lines);
    let result = if utf16 {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        fs::write(path, bytes)
    } else {
        fs::write(path, text.as_bytes())
    };
    match result {
        Ok(()) => {
            let rows = text.lines().count();
            println!(
                "wrote {} {kind:?} lines{} to {}",
                rows,
                if utf16 { " as UTF-16LE" } else { "" },
                path.display()
            );
            0
        }
        Err(e) => {
            eprintln!("could not write {}: {e}", path.display());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generated_markup_file_survives_the_parser_it_was_written_for() {
        let text = build(Kind::Markup, 20);
        let entries = crate::parser::parse_all(&text);
        assert!(entries.len() > 20, "got {}", entries.len());
        // The first line fixes the format, and it is markup.
        assert_eq!(
            crate::parser::Format::detect(text.lines().next().unwrap()),
            crate::parser::Format::Markup
        );
        // The long raw line is capped at 8192 characters ending in dots, as the reader does.
        let long = entries
            .iter()
            .find(|e| e.text.len() > 8000)
            .expect("the long row");
        assert_eq!(long.text.chars().count(), 8192);
        assert!(long.text.ends_with("..."));
        // The two-line entry is joined with CRLF, and severity 3 is an error row.
        let joined = entries
            .iter()
            .find(|e| e.text.contains("\r\n"))
            .expect("the joined row");
        assert!(
            joined
                .text
                .starts_with("This entry is spread over two lines")
        );
        assert!(entries.iter().any(|e| e.kind == Some(3)));
        // An entry with no `" type="` after the marker keeps its raw text.
        assert!(
            entries
                .iter()
                .any(|e| !e.has_attributes && e.text.contains("no attributes at all"))
        );
    }

    #[test]
    fn a_generated_legacy_file_reads_its_groups() {
        let text = build(Kind::Legacy, 12);
        let entries = crate::parser::parse_all(&text);
        let with_groups: Vec<_> = entries.iter().filter(|e| e.has_attributes).collect();
        assert!(
            with_groups.len() >= 12,
            "only {} lines read their groups",
            with_groups.len()
        );
        let first = with_groups.first().unwrap();
        assert!(
            THREADS.contains(&first.thread.unwrap()),
            "thread {:?}",
            first.thread
        );
        assert!(
            COMPONENTS.contains(&first.component.as_str()),
            "component {}",
            first.component
        );
        assert!(first.stamp().is_some(), "the timestamp did not read");
        // The leading `~` is dropped and the trailing spaces and `~` go with it.
        let trimmed = entries
            .iter()
            .find(|e| e.text.contains("Dropped tilde"))
            .unwrap();
        assert_eq!(trimmed.text, "Dropped tilde.");
        // The deliberately short group list keeps the whole line as its text.
        assert!(
            entries
                .iter()
                .any(|e| !e.has_attributes
                    && e.text.starts_with("A legacy line with only one group"))
        );
    }

    #[test]
    fn a_generated_mixed_file_stays_markup_because_of_line_one() {
        let text = build(Kind::Mixed, 15);
        assert_eq!(
            crate::parser::Format::detect(text.lines().next().unwrap()),
            crate::parser::Format::Markup
        );
        assert_eq!(Kind::parse("MIXED"), Some(Kind::Mixed));
        assert_eq!(Kind::parse("nope"), None);
    }
}
