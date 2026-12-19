//! `--mechanics-check`: runs this program's own rules on fixed inputs and compares what they
//! do with what `app/mechanics.json` claims, so the sheet is measured against the running code
//! instead of only being read.
//!
//! Three kinds of row come out of it:
//!
//! * measurements that call the same functions the window calls - the parser, the keyword
//!   rules, the highlight and filter engines, the row colours, the column text, the follow
//!   reader - on fixed fixtures, and report the value that came back;
//! * pixel measurements (`--pixels theme=file.png`) that count the colours in a real
//!   screenshot of this program, so a colour counts only when it is actually on the screen;
//! * everything the sheet holds that no rule reaches, listed as **unmeasured** with the reason,
//!   and with who can settle it: both programs open on Windows, this program alone (and on which
//!   system), or a build on the other platform. The same rows are written out beside the report as
//!   a fill-in worksheet, `click-through.md`.
//!
//! A row whose verdict is `differs` or `unknown name` makes the exit code 1, so this can gate
//! a build. Nothing here is printed by the program itself: it only runs when asked for.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

mod behaviour;
mod look;
mod measures;

/// Where the sheet is looked for: the current folder, `app/` under it (Craft Anything's
/// layout), the source folder this binary was built from, then the executable's own folder.
fn sheet_path() -> Option<PathBuf> {
    let here = std::env::current_dir().ok();
    let manifest = option_env!("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    for dir in [here.clone(), manifest, exe] {
        let Some(dir) = dir else { continue };
        let path = dir.join("mechanics.json");
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

/// The sheet as Craft Anything writes it: `{version, values: [{name, group, value, …}]}`.
struct Sheet {
    path: Option<PathBuf>,
    values: Vec<Value>,
    by_name: HashMap<String, usize>,
}

impl Sheet {
    fn load() -> Sheet {
        let path = sheet_path();
        let text = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let values = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("values")?.as_array().cloned())
            .unwrap_or_default();
        let by_name = values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some((v.get("name")?.as_str()?.to_owned(), i)))
            .collect();
        Sheet {
            path,
            values,
            by_name,
        }
    }

    fn entry(&self, name: &str) -> Option<&Value> {
        self.by_name.get(name).map(|i| &self.values[*i])
    }
}

/// One comparison, and the reason it reads that way.
struct Report<'a> {
    sheet: &'a Sheet,
    rows: Vec<Value>,
    /// How often each sheet entry has been measured, so the leftovers can be listed.
    touched: HashMap<String, usize>,
}

impl<'a> Report<'a> {
    fn new(sheet: &'a Sheet) -> Self {
        Self {
            sheet,
            rows: Vec::new(),
            touched: HashMap::new(),
        }
    }

    /// Measures a value the sheet holds as a number, a flag or an exact string, and compares
    /// the two. A measured string that sits inside the sheet's longer wording counts as the
    /// same fact, phrased shorter.
    fn eq(&mut self, name: &'static str, measured: Value, detail: impl Into<String>) {
        let Some(entry) = self.sheet.entry(name) else {
            self.push(name, measured, "unknown name", detail.into());
            return;
        };
        let want = entry.get("value").cloned().unwrap_or(Value::Null);
        let verdict = if want == measured {
            "match"
        } else if let (Some(a), Some(b)) = (want.as_str(), measured.as_str()) {
            if !b.is_empty() && a.contains(b) {
                "match"
            } else {
                "differs"
            }
        } else {
            "differs"
        };
        let detail = if verdict == "differs" {
            format!("{} · the sheet says {want}", detail.into())
        } else {
            detail.into()
        };
        self.push(name, measured, verdict, detail);
    }

    /// Measures a behaviour the sheet words as a rule, a template or a list: the probe states
    /// whether the running code follows it, and `measured` is what it actually produced.
    fn rule(&mut self, name: &'static str, held: bool, measured: Value, detail: impl Into<String>) {
        let verdict = if held { "match" } else { "differs" };
        let detail = if held {
            detail.into()
        } else {
            format!("{} · the sheet's rule does not hold", detail.into())
        };
        self.push(name, measured, verdict, detail);
    }

    /// Records what the code does where the sheet's value is prose that cannot be compared,
    /// so a person can read the two side by side.
    fn note(&mut self, name: &'static str, measured: Value, detail: impl Into<String>) {
        self.push(name, measured, "measured", detail.into());
    }

    /// A value the sheet already records as a difference from the original: measured, and
    /// marked as intended rather than as a failure.
    fn gap(&mut self, name: &'static str, measured: Value, detail: impl Into<String>) {
        self.push(name, measured, "documented difference", detail.into());
    }

    fn push(&mut self, name: &'static str, measured: Value, verdict: &str, detail: String) {
        let entry = self.sheet.entry(name);
        let group = entry
            .and_then(|v| v.get("group"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let expected = entry
            .map(|v| v.get("value").cloned().unwrap_or(Value::Null))
            .unwrap_or(Value::Null);
        *self.touched.entry(name.to_owned()).or_insert(0) += 1;
        self.rows.push(json!({
            "name": name,
            "group": group,
            "sheet": expected,
            "measured": measured,
            "verdict": verdict,
            "detail": detail,
        }));
    }

    /// Writes the report, prints what a person needs to see, and says whether it is clean.
    fn finish(self, out: &Path) -> i32 {
        // Anything measured under a name the sheet does not hold is a drifted name, not a pass.
        for name in self.touched.keys() {
            if self.sheet.entry(name).is_none() {
                println!("! {name} is measured but is not in the sheet");
            }
        }
        let mut left: Vec<Value> = Vec::new();
        for entry in &self.sheet.values {
            let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
            if !self.touched.contains_key(name) {
                let (needs, why) = unmeasured(name);
                left.push(json!({
                    "name": name,
                    "group": entry.get("group").and_then(Value::as_str).unwrap_or(""),
                    "sheet": entry.get("value").cloned().unwrap_or(Value::Null),
                    "needs": needs,
                    "why": why,
                }));
            }
        }
        left.sort_by_key(|row| {
            (
                row["needs"].as_str().unwrap_or("").to_owned(),
                row["group"].as_str().unwrap_or("").to_owned(),
                row["name"].as_str().unwrap_or("").to_owned(),
            )
        });
        let person = left
            .iter()
            .filter(|row| row["needs"].as_str() != Some(NEEDS_OTHER_BUILD))
            .count();
        let both = left
            .iter()
            .filter(|row| row["needs"].as_str() == Some(NEEDS_BOTH))
            .count();
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for row in &self.rows {
            *counts
                .entry(row["verdict"].as_str().unwrap_or(""))
                .or_default() += 1;
        }
        let report = json!({
            "version": 1,
            "sheet": {
                "path": self.sheet.path.as_ref().map(|p| p.display().to_string()),
                "values": self.sheet.values.len(),
            },
            "summary": {
                "match": counts.get("match").copied().unwrap_or(0),
                "differs": counts.get("differs").copied().unwrap_or(0),
                "measured": counts.get("measured").copied().unwrap_or(0),
                "documented difference": counts.get("documented difference").copied().unwrap_or(0),
                "unknown name": counts.get("unknown name").copied().unwrap_or(0),
                "sheet entries unmeasured": left.len(),
                "needs a person to click through": person,
                "needs both programs open": both,
            },
            "rows": self.rows,
            "unmeasured": left,
        });
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(err) =
            std::fs::write(out, serde_json::to_vec_pretty(&report).unwrap_or_default())
        {
            println!("could not write {}: {err}", out.display());
            return 2;
        }
        let bad: Vec<Value> = self
            .rows
            .iter()
            .filter(|row| {
                matches!(
                    row["verdict"].as_str(),
                    Some("differs") | Some("unknown name")
                )
            })
            .cloned()
            .collect();
        for row in &bad {
            println!(
                "MISMATCH {} = {} (sheet: {})",
                row["name"].as_str().unwrap_or(""),
                row["measured"],
                row["sheet"]
            );
            println!("    {}", row["detail"].as_str().unwrap_or(""));
        }
        let s = &report["summary"];
        println!(
            "{} of {} sheet values measured: {} match, {} differ, {} recorded, {} intended difference, {} not reachable by a rule.",
            s["match"].as_u64().unwrap_or(0)
                + s["differs"].as_u64().unwrap_or(0)
                + s["measured"].as_u64().unwrap_or(0)
                + s["documented difference"].as_u64().unwrap_or(0),
            report["sheet"]["values"].as_u64().unwrap_or(0),
            s["match"].as_u64().unwrap_or(0),
            s["differs"].as_u64().unwrap_or(0),
            s["measured"].as_u64().unwrap_or(0),
            s["documented difference"].as_u64().unwrap_or(0),
            s["sheet entries unmeasured"].as_u64().unwrap_or(0),
        );
        println!("report: {}", out.display());
        let list = report["unmeasured"].as_array().cloned().unwrap_or_default();
        if !list.is_empty() {
            println!(
                "click-through worksheet: {}",
                worksheet(out, &list).display()
            );
            println!(
                "{} of them need a person at a window: {} with CMTrace open beside this program, {} with this program alone. No build, on GitHub or anywhere else, can settle those.",
                s["needs a person to click through"].as_u64().unwrap_or(0),
                s["needs both programs open"].as_u64().unwrap_or(0),
                s["sheet entries unmeasured"].as_u64().unwrap_or(0)
                    - s["needs both programs open"].as_u64().unwrap_or(0),
            );
        }
        if bad.is_empty() { 0 } else { 1 }
    }
}

/// How each kind of click-through is done, in the person's terms.
const KINDS: &[(&str, &str)] = &[
    (
        NEEDS_BOTH,
        "CMTrace's rule for these is known only from its resources and code, so both programs have \
         to be open on the same log: compare the item, tick Same?, write what differs.",
    ),
    (
        NEEDS_OURS_WINDOWS,
        "The original's side of these is already on record, from a live capture of its window, from \
         its code, or as a decided difference. Only this program's window needs the look: read the \
         text below and check it is what the program shows.",
    ),
    (
        NEEDS_OURS_MACOS,
        "CMTrace is Windows-only and never asks for rights, so there is nothing to compare against: \
         check that Tools > Run as Administrator raises the macOS password dialog, and that \
         cancelling reads `Elevation was declined.` with the window still open. Never run these \
         rows from a build.",
    ),
    (
        NEEDS_OURS_LINUX,
        "As above, on Linux or the BSDs: check that Tools > Run as Administrator opens a terminal \
         with `sudo`, and that cancelling reads `Elevation was declined.` with the window still \
         open. Never run these rows from a build.",
    ),
    (
        NEEDS_OURS_ANY,
        "Added by this rebuild; the original has no equivalent, so only this program is checked, on \
         whichever system you are on.",
    ),
    (
        NEEDS_OTHER_BUILD,
        "No window needed: build and run this program on the other platform and the existing probes \
         read the value back.",
    ),
];

/// Escapes the one character that would break a markdown table cell.
fn cell(value: &Value) -> String {
    let text = match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    text.replace('|', "\\|").replace('\n', " ")
}

/// The click-through worksheet: every sheet value no rule reaches, grouped by the click-through
/// that settles it, with blank columns for the person to fill in. Written beside the report, so
/// a build that changes nothing else refreshes it in place.
fn worksheet(out: &Path, left: &[Value]) -> PathBuf {
    let path = out.with_file_name("click-through.md");
    let mut text = String::from(
        "# Click-through worksheet\n\n\
         Generated by `OSDFollow --mechanics-check`. These are the values in `app/mechanics.json` \
         that nothing in the program can measure, so a person looking at a window is the only check \
         that exists for them. Neither `cargo test` nor `--mechanics-check` can settle them, and a \
         CI build reports the same exit code whether they match or not.\n\n",
    );
    for (kind, prose) in KINDS {
        let rows: Vec<&Value> = left.iter().filter(|row| row["needs"] == *kind).collect();
        if rows.is_empty() {
            continue;
        }
        text.push_str(&format!(
            "## {kind} — {} {}\n\n{prose}\n\n",
            rows.len(),
            if rows.len() == 1 { "value" } else { "values" }
        ));
        text.push_str(
            "| Item | Group | What to compare | Same? | Notes |\n| --- | --- | --- | --- | --- |\n",
        );
        for row in rows {
            text.push_str(&format!(
                "| {} | {} | {} |  |  |\n",
                cell(&row["name"]),
                cell(&row["group"]),
                cell(&row["sheet"])
            ));
        }
        text.push('\n');
    }
    let known: Vec<&str> = KINDS.iter().map(|(kind, _)| *kind).collect();
    let odd: Vec<&Value> = left
        .iter()
        .filter(|row| !known.contains(&row["needs"].as_str().unwrap_or("")))
        .collect();
    if !odd.is_empty() {
        text.push_str(&format!(
            "## {} — {} values\n\n",
            NEEDS_UNCLASSIFIED,
            odd.len()
        ));
        text.push_str("| Item | Group | What to compare | Why no rule reaches it | Same? |\n| --- | --- | --- | --- | --- |\n");
        for row in &odd {
            text.push_str(&format!(
                "| {} | {} | {} | {} |  |\n",
                cell(&row["name"]),
                cell(&row["group"]),
                cell(&row["sheet"]),
                cell(&row["why"])
            ));
        }
        text.push('\n');
    }
    if std::fs::write(&path, text).is_err() {
        println!("could not write {}", path.display());
    }
    path
}

/// Who has to settle a sheet value no rule reaches, in the words the person acts on: which
/// windows have to be open and on what system. `both` is the only kind that needs CMTrace
/// running next to this program, and CMTrace runs on Windows alone.
const NEEDS_BOTH: &str = "Both programs, Windows";
const NEEDS_OURS_WINDOWS: &str = "OSDFollow only, Windows";
const NEEDS_OURS_MACOS: &str = "OSDFollow only, macOS";
const NEEDS_OURS_LINUX: &str = "OSDFollow only, Linux or the BSDs";
const NEEDS_OURS_ANY: &str = "OSDFollow only, any system";
const NEEDS_OTHER_BUILD: &str = "A build on the other platform";

/// Why a rule cannot reach a sheet value, and who can. Anything unlisted is simply a value this
/// build measures from the window's picture instead.
fn unmeasured(name: &str) -> (&'static str, &'static str) {
    match name {
        // Wording and layout known only from CMTrace's resources: its own window has to be opened.
        "menu bar"
        | "File menu"
        | "Tools menu"
        | "Help menu"
        | "Highlight dialog controls"
        | "highlight colour control"
        | "Filter Settings dialog"
        | "Find dialog"
        | "Preferences pages"
        | "merge dialog labels"
        | "Entry Properties fields"
        | "info pane rows"
        | "open on server prompt"
        | "update interval label"
        | "refresh interval label" => (
            NEEDS_BOTH,
            "window wording and layout taken from .rsrc strings and dialog templates, never from the shipped window",
        ),
        // The original's side of these is already on record, so only our window needs the look.
        "toolbar order"
        | "Save As"
        | "info pane shape"
        | "info pane value forms"
        | "window arrangement menu" => (
            NEEDS_OURS_WINDOWS,
            "the original's side is already captured from its live window or is a decided difference",
        ),
        "restart as administrator"
        | "already elevated check"
        | "declining the UAC prompt"
        | "what the elevated copy reopens" => (
            NEEDS_OURS_WINDOWS,
            "elevation is added by this rebuild; the original never asks for rights, so there is nothing to compare it against",
        ),
        "elevation on macOS" => (
            NEEDS_OURS_MACOS,
            "compiled for aarch64-apple-darwin and never run there; asking for rights on this machine would only test Windows elevation",
        ),
        "elevation on Linux and the BSDs" => (
            NEEDS_OURS_LINUX,
            "compiled for x86_64-unknown-linux-gnu and -freebsd and never run there",
        ),
        "theme controls" => (
            NEEDS_OURS_ANY,
            "added by this rebuild; the original has no palette to compare with",
        ),
        "date format outside Windows" | "settings key" => (
            NEEDS_OTHER_BUILD,
            "only the other platform's code path can answer this; this run is on Windows",
        ),
        "clipboard info pane rule" => (
            NEEDS_BOTH,
            "needs a click inside the info pane's edit in each program; the list copy path is measured, this branch is not",
        ),
        "clipboard selection walk" => (
            NEEDS_BOTH,
            "the original copies every selected row at once, this program selects one at a time: the two behaviours have to be seen",
        ),
        "clipboard format" => (
            NEEDS_OURS_WINDOWS,
            "the text handed to the clipboard is measured; its CF_UNICODETEXT payload only shows in a clipboard viewer after a paste",
        ),
        _ => (
            NEEDS_UNCLASSIFIED,
            "nothing in the app computes this value, so only the window picture compares it",
        ),
    }
}

/// A sheet value no rule reaches whose name no longer matches anything above: a rename nobody
/// noticed. `tests` fails on it, and the worksheet lists it under its own heading rather than
/// quietly dropping it.
const NEEDS_UNCLASSIFIED: &str = "Needs classifying";

/// Runs every measurement and writes the report. Returns the process exit code.
pub fn run(out: &Path, shots: &[(String, PathBuf)]) -> i32 {
    // The Date/Time column and the month-name timestamps ask the C library for the desktop's
    // own formats, so a measurement taken without this would use the wrong ones.
    crate::locale::init();
    let sheet = Sheet::load();
    if sheet.path.is_none() {
        println!(
            "mechanics.json was not found next to the program, in the current folder or in app/"
        );
    }
    let mut report = Report::new(&sheet);
    measures::syntax(&mut report);
    measures::severity(&mut report);
    measures::colours(&mut report);
    measures::highlight(&mut report);
    behaviour::filter(&mut report);
    behaviour::layout(&mut report);
    behaviour::follow(&mut report);
    behaviour::status(&mut report);
    behaviour::files(&mut report);
    look::appearance(&mut report);
    look::documented(&mut report);
    for (theme, path) in shots {
        look::pixels(&mut report, theme, path);
    }
    report.finish(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing on the person's click-through list may fall back to the catch-all reason: a sheet
    /// value renamed on one side only would silently stop being checkable by anyone.
    #[test]
    fn listed_values_are_all_classified() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("shots")
            .join("mechanics-check.json");
        let text =
            std::fs::read_to_string(&path).expect("run --mechanics-check to make the report");
        let left = serde_json::from_str::<Value>(&text).unwrap()["unmeasured"].clone();
        let rows = left.as_array().unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            let name = row["name"].as_str().unwrap();
            assert_ne!(
                unmeasured(name).0,
                NEEDS_UNCLASSIFIED,
                "{name} is listed for a person but its name matches nothing in `unmeasured`"
            );
        }
    }

    /// What the person asked about, settled by evidence on hand rather than by a guess: the
    /// original's toolbar, Save As and info pane were captured from its live window already, so
    /// only this program needs looking at; its menus and dialogs are known only from resources,
    /// so both windows have to be open; its elevation has no counterpart on macOS or Linux.
    #[test]
    fn who_has_to_click_through_what() {
        for name in [
            "menu bar",
            "File menu",
            "Tools menu",
            "Help menu",
            "Find dialog",
            "Preferences pages",
        ] {
            assert_eq!(unmeasured(name).0, NEEDS_BOTH, "{name}");
        }
        for name in [
            "toolbar order",
            "Save As",
            "info pane shape",
            "info pane value forms",
        ] {
            assert_eq!(unmeasured(name).0, NEEDS_OURS_WINDOWS, "{name}");
        }
        assert_eq!(unmeasured("elevation on macOS").0, NEEDS_OURS_MACOS);
        assert_eq!(
            unmeasured("elevation on Linux and the BSDs").0,
            NEEDS_OURS_LINUX
        );
    }
}
