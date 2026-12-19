//! OSDFollow — a free, open-source rebuild of the CMTrace log reader.
//!
//! The behaviour comes from the decompiled original (MECHANICS.md); this crate is the UI.

// The checks build a Settings by taking the defaults and changing one field, which is the clearest
// way to say "only this filter row is on"; and a stamp is a six-number tuple the original agrees on.
#![allow(clippy::field_reassign_with_default, clippy::type_complexity)]

mod check;
mod dialogs;
mod elevate;
mod locale;
mod parser;
mod settings;
mod testlog;
mod ui;
/// The release check. Off Windows nothing asks GitHub, so the helpers that only the Windows path
/// calls are read here by tests and by nobody else - the warning is about a build with no network
/// path at all, not about code that is going stale.
#[cfg_attr(not(windows), allow(dead_code))]
mod update;

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use parser::{Entry, Format, LineAccumulator};
use settings::Settings;

/// The program's own name, in the title bar, the settings folder and the elevated restart.
pub const NAME: &str = "OSDFollow";

/// The name this build carries in the About dialog and `--version`. A label, not a feature flag.
pub const EDITION: &str = "Angry Young Man";

/// What `--version` prints. The version number alone cannot tell two builds of the same release
/// apart, and the same number ships as several binaries, so the line names the commit it was
/// built from and the target it was built for. Without git around - a source tarball, a package -
/// the commit says `unknown`, which is honest rather than a guess.
pub fn version_text() -> String {
    format!(
        "{NAME} {} ({} edition), built {} for {}",
        env!("CARGO_PKG_VERSION"),
        EDITION,
        env!("OSDFOLLOW_SHA"),
        env!("OSDFOLLOW_TARGET"),
    )
}

/// One row of the log list: a single line of Courier, like the original.
pub const ROW_H: f32 = 19.0;

/// How a file's bytes are turned into text, decided once from its byte order mark.
#[derive(Clone, Copy, PartialEq, Default)]
enum Encoding {
    /// Nothing read yet, or not enough of a byte order mark to go on.
    #[default]
    Unknown,
    Utf16Le,
    Utf8,
}

pub struct Source {
    path: PathBuf,
    /// Bytes read from the file, whether or not they could be decoded yet.
    offset: u64,
    /// Text after the last newline, waiting for the rest of the line.
    partial: String,
    /// Bytes that cannot be decoded on their own - half a UTF-16 unit, or the start of a UTF-8
    /// sequence the poll cut in two - waiting at the front of the next read.
    carry: Vec<u8>,
    /// What the file's byte order mark said, as soon as enough of it has arrived to say: only the
    /// first block of a file carries one, and every later block has to be told the answer.
    encoding: Encoding,
    accumulator: LineAccumulator,
    lines: usize,
    modified: Option<SystemTime>,
    /// Entries read but not yet shown, emptied by the viewer each poll.
    fresh: Vec<Entry>,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            offset: 0,
            partial: String::new(),
            carry: Vec::new(),
            encoding: Encoding::Unknown,
            accumulator: LineAccumulator::new(),
            lines: 0,
            modified: None,
            fresh: Vec::new(),
        }
    }
}

/// One open log (or merge of logs), shown as a tab.
#[derive(Default)]
pub struct Doc {
    sources: Vec<Source>,
    entries: Vec<Entry>,
    /// Index into `entries` of the selected row.
    selected: Option<usize>,
    paused: bool,
    time_delta: bool,
}

impl Doc {
    fn title(&self) -> String {
        if self.sources.is_empty() {
            return "No log".to_owned();
        }
        if self.sources.len() > 1 {
            return format!("Merged: {} files", self.sources.len());
        }
        self.sources[0]
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.sources[0].path.display().to_string())
    }

    fn empty(&self) -> bool {
        self.sources.is_empty()
    }
}

#[derive(PartialEq)]
pub enum Dialog {
    None,
    Highlight,
    Filter,
    Find,
    Preferences,
    ErrorLookup,
    About,
    /// The merge dialog the original shows when a second log is opened into this window.
    Merge,
    /// The original's "Open on Server" prompt (0x14005f95a).
    OpenServer,
    /// Double-click a row: the original's Entry Properties dialog (0x14005e59e).
    EntryProperties,
}

pub struct TraceApp {
    docs: Vec<Doc>,
    active: usize,
    settings: Settings,
    dialog: Dialog,
    /// Working copy the dialogs edit; committed to `settings` on OK.
    draft: Settings,
    /// Whether this process already has administrator rights.
    elevated: bool,
    find_what: String,
    find_match_case: bool,
    find_up: bool,
    status: String,
    /// The text last put in the window's title bar, so it is only rewritten when it changes.
    shown_title: String,
    error: Option<String>,
    /// Table row to scroll to on the next frame (from Find).
    jump: Option<usize>,
    last_poll: Instant,
    last_check: Instant,
    ctx: egui::Context,
    shot_path: Option<PathBuf>,
    /// The renderer hands the captured frame back from its own thread.
    shot_slot: Arc<Mutex<Option<egui::ColorImage>>>,
    shot_frames: u32,
    /// A newer release, when the daily check found one. Nothing is downloaded: this says there is
    /// one and opens the release page when the person asks.
    update_notice: Option<update::Available>,
    /// The check's worker thread answers through this, taken out of the app while it waits.
    update_rx: Option<mpsc::Receiver<Option<update::Available>>>,
    err_lookup_code: String,
    err_lookup_result: Option<String>,
    /// Highlight dialog working fields.
    word_edit: String,
    word_selected: Option<usize>,
    color_edit: String,
    /// Files chosen in File > Open that are waiting on the merge dialog.
    pending: Vec<PathBuf>,
    /// The merge dialog's "Merge selected files" box.
    merge_selected: bool,
    /// The "open a log on another computer" field.
    server_path: String,
    /// Preferences dialog: which of its three pages is shown.
    prefs_tab: usize,
}

/// Starts the daily release check when it is switched on and due. Nothing leaves the machine
/// unless the person turned it on in Preferences; see `update.rs` for exactly what is asked.
fn start_update_check(settings: &Settings) -> Option<mpsc::Receiver<Option<update::Available>>> {
    if !settings.check_for_updates || !update::due(settings.update_last_check, update::epoch_now())
    {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    update::spawn(tx);
    Some(rx)
}

impl TraceApp {
    fn new(
        settings: Settings,
        elevated: bool,
        ctx: egui::Context,
        shot_path: Option<PathBuf>,
    ) -> Self {
        let find_what = settings.find_text.first().cloned().unwrap_or_default();
        let draft = settings.clone();
        let color_edit = settings.highlight_color.clone();
        // A run that exists to take a picture should not touch the network, and should not stamp
        // the last-check time into the settings file either: two runs of the same command are
        // supposed to say the same thing about the same log.
        let update_rx = if shot_path.is_some() {
            None
        } else {
            start_update_check(&settings)
        };
        Self {
            docs: vec![Doc::default()],
            active: 0,
            last_poll: Instant::now(),
            last_check: Instant::now(),
            status: "Open a log file (Ctrl+O)".to_owned(),
            shown_title: String::new(),
            settings,
            draft,
            elevated,
            ctx,
            shot_slot: Arc::new(Mutex::new(None)),
            shot_path,
            shot_frames: 0,
            update_notice: None,
            update_rx,
            dialog: Dialog::None,
            find_what,
            find_match_case: false,
            find_up: false,
            error: None,
            jump: None,
            err_lookup_code: String::new(),
            err_lookup_result: None,
            word_edit: String::new(),
            word_selected: None,
            color_edit,
            pending: Vec::new(),
            merge_selected: true,
            server_path: String::new(),
            prefs_tab: 0,
        }
    }

    /// Takes the release check's answer when it arrives, and keeps asking for a frame while it has
    /// not. A machine with no route to GitHub has to open the log list at the same speed as one
    /// with a fast link, so the window never waits on the network.
    fn poll_update_check(&mut self) {
        let Some(rx) = self.update_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(found) => {
                self.settings.update_last_check = update::epoch_now();
                self.settings.save();
                self.update_notice = found;
            }
            // Still out there: take it back and ask again in a moment.
            Err(mpsc::TryRecvError::Empty) => self.update_rx = Some(rx),
            // The worker died without an answer, which is the same as having none.
            Err(mpsc::TryRecvError::Disconnected) => {}
        }
    }

    /// The window title: our own name, plus the log this tab is following - the original
    /// keeps the full path there, which is how you tell several windows apart.
    fn window_title(&self) -> String {
        let base = if self.elevated {
            format!("{NAME} (Administrator)")
        } else {
            NAME.to_owned()
        };
        let doc = self.doc();
        match doc.sources.len() {
            0 => base.to_owned(),
            1 => format!("{base} - [{}]", doc.sources[0].path.display()),
            n => format!("{base} - [{} files]", n),
        }
    }

    fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    /// Reads whatever the open files have appended since the last poll.
    fn follow(&mut self) {
        let mut added = 0usize;
        let mut failed = None;
        {
            let doc = self.doc_mut();
            if doc.paused || doc.empty() {
                return;
            }
            for i in 0..doc.sources.len() {
                match read_more(&mut doc.sources[i]) {
                    Ok(n) => {
                        added += n;
                        doc.entries.append(&mut doc.sources[i].fresh);
                    }
                    Err(err) => failed = Some(format!("{}", err)),
                }
            }
        }
        if added > 0 {
            let settings = self.settings.clone();
            for entry in self.doc_mut().entries.iter_mut() {
                entry.highlighted = settings.matches_highlight(entry);
            }
            self.status = format!("{} added · {} entries", added, self.doc().entries.len());
        }
        if let Some(err) = failed {
            // "The file %s either does not exist or could not be accessed."
            self.error = Some(err);
        }
    }

    /// Opens logs.
    ///
    /// `into_current` merges them with the log this tab already shows instead of starting a
    /// new one - what the original does when you pick a second file, whose dialog offers
    /// "Merge selected files" (0x14005e514) and "Ignore existing lines" (0x14005e49c).
    /// Ignoring existing lines means a file this tab already follows is not read a second
    /// time; unticked, it is read again from the start and its lines replace the old ones.
    fn open(&mut self, paths: Vec<PathBuf>, into_current: bool, ignore_existing: bool) {
        let started = Instant::now();
        let merge_into = into_current && !self.doc().empty();
        let known: Vec<String> = if merge_into {
            self.doc()
                .sources
                .iter()
                .map(|s| s.path.display().to_string())
                .collect()
        } else {
            Vec::new()
        };

        let mut sources = Vec::new();
        let mut reread: Vec<String> = Vec::new();
        for path in paths {
            let shown = path.display().to_string();
            if known.contains(&shown) {
                if ignore_existing {
                    continue;
                }
                reread.push(shown);
            }
            match Source::load(path) {
                Ok(source) => sources.push(source),
                Err(err) => self.error = Some(format!("{}", err)),
            }
        }
        if sources.is_empty() {
            self.status = "Nothing new to open".to_owned();
            return;
        }
        // The original refused a file whose format differed from the log it was merged into
        // (reader `sub_140005878`): markup, old format and unrecognised lines do not share a
        // timestamp, so a mixed list would sort into nonsense.
        let want = if merge_into {
            self.doc().sources.first().and_then(Source::format)
        } else {
            sources.first().and_then(Source::format)
        };
        if let Some(want) = want {
            let mut kept = Vec::with_capacity(sources.len());
            for source in sources {
                if source.format().is_none_or(|got| got == want) {
                    kept.push(source);
                } else {
                    self.error = Some(format!(
                        "The file {} is not in a supported format for merging.",
                        source
                            .path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| source.path.display().to_string())
                    ));
                }
            }
            sources = kept;
        }
        let mut entries = Vec::new();
        for source in sources.iter_mut() {
            entries.append(&mut source.fresh);
        }
        for source in &sources {
            let shown = source.path.display().to_string();
            self.settings.touch_mru(&shown);
            if let Some(parent) = source.path.parent() {
                self.settings.last_directory = parent.display().to_string();
            }
        }
        let elapsed = started.elapsed();
        if merge_into {
            let doc = self.doc_mut();
            doc.entries.retain(|e| !reread.contains(&e.source));
            doc.sources.extend(sources);
            doc.entries.extend(entries);
            doc.selected = None;
        } else {
            let doc = Doc {
                sources,
                entries,
                ..Default::default()
            };
            if self.doc().empty() {
                self.docs[self.active] = doc;
            } else {
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
            }
        }
        // Read off the running original on 2026-12-18: after a load the newest entry is the
        // current one - its row is selected and the info pane already shows its Date/Time,
        // Thread, Component and Source, without a click.
        self.doc_mut().selected = self.doc().entries.len().checked_sub(1);
        self.status = format!(
            "{} entries · Elapsed time is {}",
            self.doc().entries.len(),
            elapsed_text(elapsed)
        );
    }

    /// File > Open: several files at once ask the merge question, like the original.
    fn open_picked(&mut self, paths: Vec<PathBuf>) {
        if paths.len() > 1 {
            self.pending = paths;
            self.dialog = Dialog::Merge;
            return;
        }
        self.open(paths, false, false);
    }

    fn close_tab(&mut self) {
        if self.docs.len() == 1 {
            self.docs[0] = Doc::default();
        } else {
            self.docs.remove(self.active);
            self.active = self.active.min(self.docs.len() - 1);
        }
        self.status = "Tab closed".to_owned();
    }

    /// Closes this window and starts a copy with administrator rights. The command the
    /// original never had: it just failed on logs it was not allowed to read.
    fn restart_as_admin(&mut self) {
        if self.elevated {
            self.status = "OSDFollow is already running as administrator".to_owned();
            return;
        }
        let args = self.resume_args();
        match elevate::relaunch(&args) {
            Ok(()) => {
                self.settings.save();
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(message) => self.status = message,
        }
    }

    /// The open files as arguments for a new copy: one `--tab` group per tab, so an
    /// elevated restart lands on the same logs. `--screenshot` is never repeated.
    fn resume_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        for doc in &self.docs {
            if doc.sources.is_empty() {
                continue;
            }
            args.push("--tab".to_owned());
            for source in &doc.sources {
                args.push(source.path.display().to_string());
            }
        }
        args
    }

    /// The indexes into `doc.entries` that pass the filter, in file order.
    fn visible(&self, doc: &Doc) -> Vec<usize> {
        doc.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| self.settings.entry_passes(e))
            .map(|(i, _)| i)
            .collect()
    }

    /// `Copy to Clipboard` (Ctrl+C): the selected row as the original writes it - the shown
    /// columns tab-separated (`parser::row_text`), not the raw source line. `sub_1400071d8`.
    fn copy_selection(&mut self) {
        let shown = self.settings.shown_columns();
        let text = self
            .doc()
            .selected
            .and_then(|i| self.doc().entries.get(i))
            .map(|e| crate::parser::row_text(e, &shown))
            .unwrap_or_default();
        if !text.is_empty() {
            self.ctx.copy_text(text);
        }
    }

    /// `Copy All to Clipboard` (Ctrl+Shift+C): every row the filter leaves, in file order,
    /// as `sub_1400071d8` builds it for a multi-row selection.
    fn copy_all(&mut self) {
        let shown = self.settings.shown_columns();
        let doc = self.doc();
        let rows = self.visible(doc);
        let text = crate::parser::clipboard_text(rows.iter().map(|i| &doc.entries[*i]), &shown);
        if !text.is_empty() {
            self.ctx.copy_text(text);
            self.status = format!("{} entries copied to the clipboard", rows.len());
        }
    }

    /// Find next (F3) and find previous (Shift+F3) inside the visible rows.
    fn find(&mut self, forward: bool) {
        if self.find_what.is_empty() {
            self.dialog = Dialog::Find;
            return;
        }
        let doc = self.doc();
        let visible = self.visible(doc);
        if visible.is_empty() {
            self.status = "No matches found".to_owned();
            return;
        }
        let needle = self.find_what.clone();
        let case = self.find_match_case;
        let matched = |entry: &Entry| {
            if case {
                entry.raw.contains(&needle)
            } else {
                entry.raw.to_lowercase().contains(&needle.to_lowercase())
            }
        };
        let from = doc.selected.unwrap_or(usize::MAX);
        let pos = visible.iter().take_while(|i| **i != from).count();
        let len = visible.len();
        // The original wraps around and can search upwards.
        for step in 1..=len {
            let idx = if forward {
                (pos + step) % len
            } else {
                (pos + len - step) % len
            };
            let row = visible[idx];
            if matched(&doc.entries[row]) {
                self.doc_mut().selected = Some(row);
                self.jump = Some(idx);
                self.status = format!("Match at entry {}", row + 1);
                self.remember_find();
                return;
            }
        }
        self.status = "No matches found".to_owned();
    }

    fn remember_find(&mut self) {
        if self.find_what.is_empty() {
            return;
        }
        self.settings.find_text.retain(|t| t != &self.find_what);
        self.settings.find_text.insert(0, self.find_what.clone());
        self.settings.find_text.truncate(8);
    }

    fn save_as(&self, path: &Path) -> std::io::Result<()> {
        let text = self
            .doc()
            .entries
            .iter()
            .map(|e| e.raw.as_str())
            .collect::<Vec<_>>()
            .join("\r\n");
        std::fs::write(path, text)
    }

    /// The original sent the log to a printer (`sub_1400038d8`); a printable page in a file
    /// is the portable form. It keeps the original's column set (the PrintColumn number),
    /// its Courier New 10 pt and its ` | ` separator (0x140035440).
    fn export_html(&self, path: &Path) -> std::io::Result<()> {
        let doc = self.doc();
        let rows = self.visible(doc);
        let landscape = self.settings.print_orientation == "landscape";
        let count = crate::dialogs::print_columns(&self.settings);
        let mut out = String::new();
        out.push_str("<!doctype html><meta charset=\"utf-8\"><title>");
        out.push_str(&html_escape(&doc.title()));
        out.push_str(
            "</title><style>body{font-family:'Courier New',monospace;font-size:10pt;margin:12mm}",
        );
        out.push_str("table{border-collapse:collapse;width:100%}td{vertical-align:top;padding:0 4pt;white-space:pre-wrap}");
        out.push_str("thead th{text-align:left;border-bottom:1px solid #000}");
        out.push_str("@media print{thead{display:table-header-group}@page{size:A4 ");
        out.push_str(if landscape { "landscape" } else { "portrait" });
        out.push_str("}}</style><table><thead><tr>");
        for name in &settings::COLUMNS[..count] {
            out.push_str(&format!("<th>{name}</th>"));
        }
        out.push_str("</tr></thead><tbody>");
        for row in rows {
            let e = &doc.entries[row];
            let style = match self.settings.row_colors(e, false) {
                Some((bg, fg)) => format!(
                    " style=\"background:#{:02X}{:02X}{:02X};color:#{:02X}{:02X}{:02X}\"",
                    bg.r(),
                    bg.g(),
                    bg.b(),
                    fg.r(),
                    fg.g(),
                    fg.b()
                ),
                None => String::new(),
            };
            out.push_str("<tr>");
            let cells = [
                e.text.clone(),
                e.component.clone(),
                e.date_time_display(),
                e.export_thread(),
            ];
            for cell in &cells[..count] {
                out.push_str(&format!("<td{style}>{}</td>", html_escape(cell)));
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table>");
        std::fs::write(path, out)
    }
}

impl Source {
    /// The format this file's first line fixed for it, once it has read a line.
    fn format(&self) -> Option<Format> {
        self.accumulator.format()
    }

    fn load(path: PathBuf) -> std::io::Result<Self> {
        let mut source = Source {
            path,
            ..Default::default()
        };
        read_more(&mut source)?;
        Ok(source)
    }
}

/// Reads the bytes a file has grown by and turns them into entries in `source.fresh`.
fn read_more(source: &mut Source) -> std::io::Result<usize> {
    let mut file = std::fs::File::open(&source.path)?;
    let meta = file.metadata()?;
    // A smaller file means it was replaced or truncated: read it again from the start.
    if meta.len() < source.offset {
        source.offset = 0;
        source.partial.clear();
        source.carry.clear();
        source.encoding = Encoding::Unknown;
        source.accumulator = LineAccumulator::new();
    }
    if meta.len() == source.offset {
        source.modified = meta.modified().ok();
        // A file that stops growing with an unterminated entry still shows what it has.
        // shortcut: a writer pausing mid-entry across one poll flushes that entry early.
        if let Some(entry) = source.accumulator.finish() {
            source.fresh.push(entry);
            return Ok(1);
        }
        return Ok(0);
    }
    file.seek(SeekFrom::Start(source.offset))?;
    let mut bytes = Vec::with_capacity((meta.len() - source.offset) as usize);
    file.read_to_end(&mut bytes)?;
    source.offset += bytes.len() as u64;
    source.modified = meta.modified().ok();

    // Whatever the last poll could not decode goes in front of what was added since; together they
    // are a whole number of characters again. The bytes left over at the end are held back rather
    // than consumed - taking them anyway is what put every later read out of step.
    // shortcut: a file that ends in the middle of a character loses that character, as a lossy
    // read would; upgrade if a real log shows it mattering.
    let mut buf = std::mem::take(&mut source.carry);
    buf.extend_from_slice(&bytes);
    let (mut text, tail) = decode(&buf, &mut source.encoding);
    source.carry = tail;
    if !source.partial.is_empty() {
        text.insert_str(0, &std::mem::take(&mut source.partial));
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    source.partial = lines.pop().unwrap_or_default().to_owned();
    let mut added = 0;
    for line in lines {
        source.lines += 1;
        if let Some(entry) = source
            .accumulator
            .push(line.trim_end_matches('\r'), source.lines)
        {
            source.fresh.push(entry);
            added += 1;
        }
    }
    Ok(added)
}

/// The original reads ANSI and Unicode logs; lossy UTF-8 plus UTF-16LE covers both. Alongside the
/// text it returns the bytes at the end that are only part of a character, for the reader to put
/// in front of the next block: following a live file means a read can land between the two halves
/// of a UTF-16 unit or in the middle of a UTF-8 sequence, and decoding those halves anyway turns
/// everything after that point into `?`.
fn decode(bytes: &[u8], encoding: &mut Encoding) -> (String, Vec<u8>) {
    if *encoding == Encoding::Unknown {
        // The byte order mark is the only thing that says which of the two this is, and a read can
        // catch part of it; part of a mark waits for the rest instead of guessing.
        if bytes.starts_with(&[0xFF, 0xFE]) {
            *encoding = Encoding::Utf16Le;
            return decode_utf16(&bytes[2..]);
        }
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            *encoding = Encoding::Utf8;
            return decode_utf8(&bytes[3..]);
        }
        if [0xFF].as_slice().starts_with(bytes) || [0xEF, 0xBB].starts_with(bytes) {
            return (String::new(), bytes.to_vec());
        }
        *encoding = Encoding::Utf8;
    }
    match *encoding {
        Encoding::Utf16Le => decode_utf16(bytes),
        _ => decode_utf8(bytes),
    }
}

/// UTF-16LE. A trailing odd byte is half a unit, and a trailing high surrogate is half a
/// character: an emoji is written as two units, so a read landing between them decodes as two `?`
/// unless the first half waits for the second. Holding only the odd byte was not enough - the
/// property test over a log containing an emoji is what showed it.
fn decode_utf16(bytes: &[u8]) -> (String, Vec<u8>) {
    let whole = bytes.len() - bytes.len() % 2;
    let high_surrogate = whole >= 2
        && (0xD800..=0xDBFF).contains(&u16::from_le_bytes([bytes[whole - 2], bytes[whole - 1]]));
    let keep = if high_surrogate { whole - 2 } else { whole };
    let units: Vec<u16> = bytes[..keep]
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    (String::from_utf16_lossy(&units), bytes[keep..].to_vec())
}

/// UTF-8: `valid_up_to` is everything complete and legal. The rest is either the start of a
/// character still on its way (no `error_len`), which is held back, or bytes that will never be
/// legal, which stay replaced the way a lossy read replaces them.
fn decode_utf8(bytes: &[u8]) -> (String, Vec<u8>) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_owned(), Vec::new()),
        Err(e) if e.error_len().is_some() => {
            (String::from_utf8_lossy(bytes).into_owned(), Vec::new())
        }
        Err(e) => (
            String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(),
            bytes[e.valid_up_to()..].to_vec(),
        ),
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// "Elapsed time is %luh %lum %lus %lums (%lu.%03lu seconds)" — string 0x14005fa9e.
fn elapsed_text(d: Duration) -> String {
    let ms = d.as_millis() as u64;
    format!(
        "{}h {}m {}s {}ms ({}.{:03} seconds)",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000,
        ms / 1000,
        ms % 1000
    )
}

/// The window and taskbar icon, decoded from the same PNG `assets/make-icon.ps1` builds the shell
/// icons from, so the window and the file can never disagree. An unreadable icon is not worth a
/// failed start: the window simply keeps whatever the window layer would have used.
fn window_icon() -> Option<std::sync::Arc<egui::IconData>> {
    let bytes: &[u8] = include_bytes!("../assets/icon-32.png");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    // The window layer wants width*height*4 bytes of unmultiplied RGBA; anything else is a
    // different asset than this function was written for.
    (rgba.len() == info.width as usize * info.height as usize * 4).then(|| {
        std::sync::Arc::new(egui::IconData {
            rgba,
            width: info.width,
            height: info.height,
        })
    })
}

fn install_font(ctx: &egui::Context) -> Option<&'static str> {
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded = None;
    for path in [
        "C:\\Windows\\Fonts\\cour.ttf",
        "C:\\Windows\\Fonts\\Courier New.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/Library/Fonts/Courier New.ttf",
        "/System/Library/Fonts/Menlo.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("log".to_owned(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "log".to_owned());
            loaded = Some(path);
            break;
        }
    }
    ctx.set_fonts(fonts);
    loaded
}

/// Installs both palettes once. egui keeps a style per theme and picks the live one from
/// the theme preference, so switching is one call and the widgets never rebuild.
fn install_palettes(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Light, palette(false));
    ctx.set_visuals_of(egui::Theme::Dark, palette(true));
}

/// The original is a plain Win32 program: grey menus and toolbar (COLOR_BTNFACE), a white
/// log list (COLOR_WINDOW) with black text (COLOR_WINDOWTEXT), blue selection
/// (COLOR_HIGHLIGHT), square corners. `Light` is those colours; `Dark` keeps the same roles
/// and shapes in dark values, which the original - a 2003 Win32 app - never had.
fn palette(dark: bool) -> egui::Visuals {
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let grey = |n: u8| egui::Color32::from_rgb(n, n, n);
    // #2D2D30: the dark grey the sheet records, one step blue-ward of plain 45.
    let face = if dark {
        egui::Color32::from_rgb(45, 45, 48)
    } else {
        grey(240)
    };
    v.panel_fill = face;
    v.window_fill = face;
    v.faint_bg_color = grey(if dark { 37 } else { 225 });
    // The log list and every typed field sit on this: COLOR_WINDOW, near-black in Dark.
    v.extreme_bg_color = if dark { grey(24) } else { egui::Color32::WHITE };
    v.hyperlink_color = if dark {
        egui::Color32::from_rgb(96, 169, 232)
    } else {
        egui::Color32::from_rgb(0, 102, 204)
    };
    v.selection.bg_fill = egui::Color32::from_rgb(0, 120, 215);
    v.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    v.window_corner_radius = 0.0.into();
    let text = if dark {
        grey(230)
    } else {
        egui::Color32::BLACK
    };
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = 0.0.into();
        widget.bg_fill = face;
        widget.bg_stroke.color = grey(if dark { 82 } else { 160 });
        widget.fg_stroke.color = text;
    }
    v.widgets.inactive.weak_bg_fill = face;
    v.widgets.hovered.weak_bg_fill = if dark {
        egui::Color32::from_rgb(62, 66, 72)
    } else {
        egui::Color32::from_rgb(229, 241, 251)
    };
    v.widgets.active.weak_bg_fill = if dark {
        egui::Color32::from_rgb(44, 86, 134)
    } else {
        egui::Color32::from_rgb(204, 228, 247)
    };
    v.widgets.noninteractive.bg_stroke.color = grey(if dark { 90 } else { 170 });
    v
}

/// Applies the theme choice. Called every frame, so `Follow OS` keeps up with the system
/// without watching for a theme event; a change asks for one more frame to draw the new one.
fn apply_theme(ctx: &egui::Context, theme: settings::Theme) {
    let want = theme.resolve(system_theme(ctx));
    if ctx.theme() != want {
        ctx.set_theme(want);
        ctx.request_repaint();
    }
}

/// What the desktop reports as its own theme. Windows and macOS hand it over live; on the
/// other systems the window layer never reports one, so the desktop's setting is asked once
/// and kept, and nothing is reported at all when there is no way to ask.
fn system_theme(ctx: &egui::Context) -> Option<egui::Theme> {
    ctx.system_theme().or_else(|| {
        locale::desktop_prefers_dark().map(|dark| {
            if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            }
        })
    })
}

/// A flag that needs something after it, or a complaint at the command line. One rule for every
/// such flag: `--mechanics-check` with nothing after it used to fall through and open a window the
/// person had just said they did not want, and `--lines nonsense` used to mean 60.
fn wanted<T>(arg: &str, hint: &str, value: Option<T>) -> T {
    value.unwrap_or_else(|| {
        eprintln!("{arg} {hint}");
        std::process::exit(2);
    })
}

fn main() -> eframe::Result {
    let mut shot_path: Option<PathBuf> = None;
    // One entry per tab; `--tab` starts a new one.
    let mut tabs: Vec<Vec<PathBuf>> = Vec::new();
    // `--dialog <name>` opens one dialog on start, so a dialog can be shown and pictured.
    let mut dialog: Option<String> = None;
    // `--theme dark|light|system` picks the palette for this run only.
    let mut theme: Option<settings::Theme> = None;
    // `--make-test-log out.log` writes a synthetic log and exits. `--format` picks the family of
    // lines, `--lines` how many generated entries on top of the fixed edge cases, `--utf16` asks
    // for the UTF-16LE byte order mark the reader also has to handle.
    let mut test_log: Option<PathBuf> = None;
    let mut test_kind = testlog::Kind::Mixed;
    let mut test_lines = 60usize;
    let mut test_utf16 = false;
    let mut args = std::env::args().skip(1);
    // `--mechanics-check <out.json>` measures the running rules against app/mechanics.json and
    // exits; `--pixels theme=file.png` adds colour measurements taken from a screenshot.
    let mut check_out: Option<PathBuf> = None;
    let mut shots: Vec<(String, PathBuf)> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--version" || arg == "-V" {
            println!("{}", version_text());
            std::process::exit(0);
        } else if arg == "--screenshot" {
            shot_path = Some(wanted(
                "--screenshot",
                "wants a file to write, e.g. --screenshot out.png",
                args.next().map(PathBuf::from),
            ));
        } else if arg == "--mechanics-check" {
            check_out = Some(wanted(
                "--mechanics-check",
                "wants a report path, e.g. --mechanics-check report.json",
                args.next().map(PathBuf::from),
            ));
        } else if arg == "--pixels" {
            if let Some(value) = args.next() {
                let (theme, path) = match value.split_once('=') {
                    Some((theme, path)) => (theme.to_owned(), path.to_owned()),
                    None => ("light".to_owned(), value),
                };
                shots.push((theme, PathBuf::from(path)));
            }
        } else if arg == "--dialog" {
            dialog = args.next();
        } else if arg == "--theme" {
            theme = match args.next().as_deref() {
                Some("dark") => Some(settings::Theme::Dark),
                Some("light") => Some(settings::Theme::Light),
                Some("system") => Some(settings::Theme::System),
                _ => None,
            };
        } else if arg == "--make-test-log" {
            test_log = Some(wanted(
                "--make-test-log",
                "wants a file to write, e.g. --make-test-log sample.log",
                args.next().map(PathBuf::from),
            ));
        } else if arg == "--format" {
            test_kind = wanted(
                "--format",
                "wants markup, legacy, plain or mixed",
                args.next().and_then(|v| testlog::Kind::parse(&v)),
            );
        } else if arg == "--lines" {
            test_lines = wanted(
                "--lines",
                "wants a number of lines, e.g. --lines 500",
                args.next().and_then(|v| v.parse().ok()),
            );
        } else if arg == "--utf16" {
            test_utf16 = true;
        } else if arg == "--tab" {
            tabs.push(Vec::new());
        } else if !arg.starts_with('-') {
            if tabs.is_empty() {
                tabs.push(Vec::new());
            }
            tabs.last_mut().unwrap().push(PathBuf::from(arg));
        }
    }

    // Measuring the rules needs no window at all, so it runs and exits before one is made.
    if let Some(out) = check_out {
        std::process::exit(check::run(&out, &shots));
    }

    // Neither does writing a synthetic log.
    if let Some(path) = test_log {
        std::process::exit(testlog::write(&path, test_kind, test_lines, test_utf16));
    }

    // The Date/Time column asks the system for its formats; on unix that means adopting the
    // desktop's locale before the first row is drawn.
    locale::init();

    let elevated = elevate::is_elevated();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1160.0, 720.0])
        .with_min_inner_size([620.0, 300.0])
        .with_title(if elevated {
            // Windows programs conventionally mark an elevated window.
            format!("{NAME} (Administrator)")
        } else {
            NAME.to_owned()
        });
    if shot_path.is_some() {
        // A screenshot run must not steal the screen from the user.
        viewport = viewport
            .with_active(false)
            .with_window_level(egui::WindowLevel::AlwaysOnBottom);
    }
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let args = MoveArgs {
        shot_path,
        opens: tabs,
        dialog,
        theme,
    };
    eframe::run_native(
        "osdfollow",
        options,
        Box::new(move |cc| {
            install_font(&cc.egui_ctx);
            install_palettes(&cc.egui_ctx);
            let mut settings = Settings::load();
            // `--theme` overrides the saved choice without rewriting it, so either palette
            // can be started directly - including from Craft Anything's screenshot runs.
            if let Some(theme) = args.theme {
                settings.theme = theme;
            }
            let mut app = TraceApp::new(settings, elevated, cc.egui_ctx.clone(), args.shot_path);
            let mut opened = false;
            for tab in args.opens {
                if !tab.is_empty() {
                    // Several files in one group arrive already merged.
                    app.open(tab, false, false);
                    opened = true;
                }
            }
            if !opened && let Some(path) = sample_log() {
                // So the window is never empty on a first run.
                app.open(vec![path], false, false);
            }
            app.draft = app.settings.clone();
            // Show one dialog from the command line, so its page can be checked like the
            // window itself. `--dialog entry` needs a selected row, `--dialog merge` files.
            match args.dialog.as_deref() {
                Some("highlight") => app.dialog = Dialog::Highlight,
                Some("filter") => app.dialog = Dialog::Filter,
                Some("find") => app.dialog = Dialog::Find,
                Some("preferences") => app.dialog = Dialog::Preferences,
                Some("printing") => {
                    app.dialog = Dialog::Preferences;
                    app.prefs_tab = 1;
                }
                Some("advanced") => {
                    app.dialog = Dialog::Preferences;
                    app.prefs_tab = 2;
                }
                Some("lookup") => app.dialog = Dialog::ErrorLookup,
                Some("about") => app.dialog = Dialog::About,
                Some("entry") => {
                    app.doc_mut().selected = Some(0);
                    app.dialog = Dialog::EntryProperties;
                }
                Some("merge") => {
                    app.pending = vec![PathBuf::from("a.log"), PathBuf::from("b.log")];
                    app.dialog = Dialog::Merge;
                }
                Some("server") => app.dialog = Dialog::OpenServer,
                _ => {}
            }
            Ok(Box::new(app))
        }),
    )
}

struct MoveArgs {
    shot_path: Option<PathBuf>,
    opens: Vec<Vec<PathBuf>>,
    dialog: Option<String>,
    theme: Option<settings::Theme>,
}

/// A short sample log written into the settings directory on first run.
fn sample_log() -> Option<PathBuf> {
    let path = settings::config_dir().join("sample.log");
    if path.exists() {
        return Some(path);
    }
    std::fs::create_dir_all(path.parent()?).ok()?;
    let text = include_str!("../sample.log");
    std::fs::write(&path, text).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::{EDITION, Encoding, NAME, PathBuf, Source, decode, read_more, version_text};

    /// Decodes a finished file in one block, the way opening it does.
    fn one_block(bytes: &[u8]) -> String {
        let mut encoding = Encoding::Unknown;
        let (text, carry) = decode(bytes, &mut encoding);
        assert!(
            carry.is_empty(),
            "a finished file left {} bytes over",
            carry.len()
        );
        text
    }

    /// The same bytes as two reads with the reader's held-back bytes between them, which is what
    /// following a growing file looks like from inside the decoder.
    fn two_blocks(bytes: &[u8], cut: usize) -> String {
        let mut encoding = Encoding::Unknown;
        let (mut text, mut carry) = decode(&bytes[..cut], &mut encoding);
        carry.extend_from_slice(&bytes[cut..]);
        let (rest, _) = decode(&carry, &mut encoding);
        text.push_str(&rest);
        text
    }

    #[test]
    fn a_log_cut_between_the_two_bytes_of_a_character_still_says_the_same_thing() {
        // Following a live file reads whatever was appended since the last poll, so a read lands
        // between the halves of a character as often as not. Consuming those halves used to move
        // the read position a byte ahead of the characters, which turned everything after it in a
        // UTF-16 log into `?`. The three shapes ConfigMgr logs come in all get split at every
        // byte they can be split at.
        let text = "line one\n<![LOG[copying]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" \
                    type=\"1\" thread=\"2\">\nune ligne avec é \u{1F600}\n";
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        let utf8_marked = format!("\u{feff}{text}").into_bytes();
        for (name, bytes) in [
            ("utf-16le", utf16.as_slice()),
            ("utf-8 with a mark", utf8_marked.as_slice()),
            ("utf-8", text.as_bytes()),
        ] {
            let whole = one_block(bytes);
            for cut in 0..=bytes.len() {
                let read = two_blocks(bytes, cut);
                assert_eq!(read, whole, "{name} split at byte {cut}");
                let _ = crate::parser::parse_all(&read);
            }
        }
    }

    #[test]
    fn a_character_still_being_written_waits_for_the_rest_of_it() {
        // The two halves of the same decision, spelled out: a block that ends in half a character
        // says nothing about it and hands the half back, and the next block finishes it.
        let mut encoding = Encoding::Unknown;
        let (text, mut carry) = decode(&[0xFF, 0xFE, 0xAC], &mut encoding);
        assert_eq!(text, "");
        assert_eq!(carry, vec![0xAC]);
        carry.push(0x20);
        assert_eq!(decode(&carry, &mut encoding).0, "\u{20AC}");

        let mut encoding = Encoding::Unknown;
        let (text, mut carry) = decode(b"caf\xC3", &mut encoding);
        assert_eq!(text, "caf");
        assert_eq!(carry, vec![0xC3]);
        carry.push(0xA9);
        assert_eq!(decode(&carry, &mut encoding).0, "é");
    }

    /// A uniquely named temporary log, because tests run in parallel and must not read each
    /// other's file.
    fn temp_log(bytes: &[u8]) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("osdfollow-follow-{}-{n}.log", std::process::id()));
        std::fs::write(&path, bytes).expect("temp dir writable");
        path
    }

    fn texts(entries: &[crate::parser::Entry]) -> Vec<String> {
        entries.iter().map(|e| e.text.clone()).collect()
    }

    /// Reading a finished file, the way double-clicking it does.
    fn read_whole(bytes: &[u8]) -> Vec<String> {
        let path = temp_log(bytes);
        let mut source = Source::load(path.clone()).expect("file opens");
        let _ = read_more(&mut source);
        let shown = texts(&source.fresh);
        let _ = std::fs::remove_file(&path);
        shown
    }

    /// The same bytes arriving as a file someone is still writing: a block at a time, with the
    /// reader polling in between. This is where the read position and the held-back bytes either
    /// agree or quietly stop agreeing, which is how the UTF-16 bug survived unit tests.
    fn read_in_blocks(bytes: &[u8], step: usize) -> Vec<String> {
        let path = temp_log(&[]);
        let mut source = Source::load(path.clone()).expect("empty file opens");
        let mut written = 0;
        while written < bytes.len() {
            written = (written + step).min(bytes.len());
            std::fs::write(&path, &bytes[..written]).expect("file grows");
            let _ = read_more(&mut source);
        }
        let shown = texts(&source.fresh);
        let _ = std::fs::remove_file(&path);
        shown
    }

    #[test]
    fn following_a_growing_log_says_the_same_as_opening_it_once_finished() {
        let text = "line one\n<![LOG[copying]LOG]!><time=\"1:1:1.1\" date=\"01-01-2026\" \
                    type=\"1\" thread=\"2\">\nune ligne avec é \u{1F600}\n";
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        for (name, bytes) in [("utf-16le", utf16.as_slice()), ("utf-8", text.as_bytes())] {
            let expected = read_whole(bytes);
            assert!(expected.len() > 1, "the sample should yield rows");
            for step in [1, 3, 5, 4096] {
                assert_eq!(
                    read_in_blocks(bytes, step),
                    expected,
                    "{name} arriving in {step}-byte blocks"
                );
            }
        }
    }

    #[test]
    fn the_version_line_names_the_build_not_just_the_release() {
        // One version number ships as several binaries, so the line has to say which one this is.
        let text = version_text();
        assert!(text.contains(NAME), "{text}");
        assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
        assert!(text.contains(EDITION), "{text}");
        assert!(text.contains(env!("OSDFOLLOW_SHA")), "{text}");
        assert!(text.contains(env!("OSDFOLLOW_TARGET")), "{text}");
    }

    #[test]
    fn a_utf8_byte_order_mark_is_removed_only_at_the_start() {
        let bytes = [
            0xEF, 0xBB, 0xBF, b'h', b'e', b'l', b'l', b'o', 0xEF, 0xBB, 0xBF, b'!',
        ];
        assert_eq!(one_block(&bytes), "hello\u{feff}!");
        // A body read after the first block has no mark to remove: the mark belongs to the file's
        // opening bytes, and a later one is content.
        let mut encoding = Encoding::Utf8;
        assert!(decode(&bytes, &mut encoding).0.starts_with('\u{feff}'));
    }
}
