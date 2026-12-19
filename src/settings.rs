//! Stored settings, the filter engine and the highlight rules.
//!
//! The field names match the value names the original kept under its settings key
//! (MECHANICS.md section 9); they live in a JSON file because the registry is Windows-only.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::parser::{Entry, Severity};

/// A clause of the Filter dialog. Strings are compared case-insensitively,
/// "before"/"after" compare the timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Clause {
    #[default]
    Equal,
    NotEqual,
    Contains,
    NotContains,
    Before,
    After,
}

pub const CLAUSES: [&str; 6] = [
    "is equal to",
    "is not equal to",
    "contains",
    "does not contain",
    "is before",
    "is after",
];

impl Clause {
    pub fn label(self) -> &'static str {
        CLAUSES[self as usize]
    }
}

/// How the window is coloured, chosen on the Tools > Theme menu and in Preferences.
/// CMTrace itself has no theme: it asks Windows for its colours with `GetSysColor`
/// (MECHANICS.md 4), which is what `System` rebuilds - the classic grey palette on a
/// light-mode OS. `Light` is that same palette fixed; `Dark` is its shape in dark values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme {
    /// The original's flat Win32 look: grey chrome, white log list, black text.
    #[default]
    Light,
    /// The same shapes and colours per role, inverted.
    Dark,
    /// Whatever the OS reports; egui switches live when the person changes it.
    System,
}

/// The menu and Preferences labels for each mode, in menu order.
pub const THEMES: [(Theme, &str); 3] = [
    (Theme::Dark, "Dark"),
    (Theme::Light, "Light"),
    (Theme::System, "Follow OS"),
];

impl Theme {
    pub fn label(self) -> &'static str {
        THEMES
            .iter()
            .find(|(t, _)| *t == self)
            .map(|(_, l)| *l)
            .unwrap_or("Light")
    }

    /// The palette to draw with. Resolved every frame, so `Follow OS` moves with the
    /// system. Where the OS theme cannot be read - some window managers - the original's
    /// classic light palette is used.
    pub fn resolve(self, system: Option<egui::Theme>) -> egui::Theme {
        match self {
            Theme::Light => egui::Theme::Light,
            Theme::Dark => egui::Theme::Dark,
            Theme::System => system.unwrap_or(egui::Theme::Light),
        }
    }
}

/// One of the four filter rows of the Filter Settings dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterRow {
    pub enabled: bool,
    pub value: String,
    pub clause: Clause,
}

impl Default for FilterRow {
    fn default() -> Self {
        Self {
            enabled: false,
            value: String::new(),
            clause: Clause::Contains,
        }
    }
}

/// Everything the app remembers between runs, named as in the original.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub update_interval_ms: u64,
    pub refresh_interval_lines: usize,
    pub highlight_text: Vec<String>,
    pub highlight_case_sensitive: bool,
    pub highlight_color: String,
    pub filter_text: FilterRow,
    pub filter_component: FilterRow,
    pub filter_thread: FilterRow,
    pub filter_time: FilterRow,
    pub column_state: Vec<bool>,
    pub print_column: usize,
    pub print_orientation: String,
    pub find_text: Vec<String>,
    pub last_directory: String,
    pub ignore_existing_lines: bool,
    /// Whether to ask GitHub about once a day for a newer release. Off by default: this is a tool
    /// people run on machines whose networking has already been decided.
    pub check_for_updates: bool,
    /// When the release check last ran, in seconds since the epoch; 0 means never.
    pub update_last_check: u64,
    pub mru: Vec<String>,
    pub show_info_pane: bool,
    pub show_details: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            update_interval_ms: 500,
            refresh_interval_lines: 0,
            highlight_text: Vec::new(),
            highlight_case_sensitive: false,
            highlight_color: "FFFF00".to_owned(),
            filter_text: FilterRow::default(),
            filter_component: FilterRow::default(),
            filter_thread: FilterRow {
                // The Thread row only ever compares numbers for equality (MECHANICS.md 7).
                clause: Clause::Equal,
                ..Default::default()
            },
            filter_time: FilterRow {
                clause: Clause::After,
                ..Default::default()
            },
            column_state: vec![true; 4],
            print_column: 0,
            print_orientation: "portrait".to_owned(),
            find_text: Vec::new(),
            last_directory: String::new(),
            ignore_existing_lines: false,
            // Off by default: a log viewer for deployment estates runs on machines whose networking
            // has already been decided by someone who is not here.
            check_for_updates: false,
            update_last_check: 0,
            mru: Vec::new(),
            show_info_pane: true,
            show_details: true,
        }
    }
}

/// The original used a registry key; a file in the user's config dir is the portable form.
pub fn config_dir() -> PathBuf {
    config_dir_named("osdfollow")
}

fn config_dir_named(name: &str) -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h.to_string_lossy().into_owned()).join(".config"))
            })
        });
    base.unwrap_or_else(|| PathBuf::from(".")).join(name)
}

impl Settings {
    /// The bytes of a `settings.json`, or nothing when they are not settings. A file edited by
    /// hand, cut short by a full disk or left half-written by a power cut must not stop the
    /// window opening, so a failure here means the caller's defaults rather than an error.
    pub fn from_bytes(bytes: &[u8]) -> Option<Settings> {
        let mut settings: Settings = serde_json::from_slice(bytes).ok()?;
        // A list shorter than the columns is legal JSON - a file from an older build, a hand edit -
        // and Preferences reads one entry per column name, so an empty list would panic there.
        // Normalising where the file is read is one line instead of a guard in every reader.
        settings.column_state.resize(COLUMNS.len(), true);
        Some(settings)
    }

    /// Reads this program's settings, falling back to the folder it used before it was
    /// named OSDFollow so an upgrade keeps the person's highlights, filters and recent files.
    pub fn load() -> Self {
        [config_dir(), config_dir_named("trace-log-viewer")]
            .iter()
            .filter_map(|dir| std::fs::read(dir.join("settings.json")).ok())
            .find_map(|bytes| Self::from_bytes(&bytes))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let path = dir.join("settings.json");
        let Ok(json) = serde_json::to_vec_pretty(self) else {
            return;
        };
        // Written beside the file and renamed over it, because writing in place truncates first:
        // a full disk or a window closed mid-write would leave half a file, and half a file reads
        // as no settings at all, so the person's highlights and filters would be gone with nothing
        // saying why. A rename within one folder is all of one file or none of it.
        let temp = path.with_extension("json.new");
        if std::fs::write(&temp, json).is_ok() {
            let _ = std::fs::rename(&temp, &path);
        }
    }

    pub fn touch_mru(&mut self, path: &str) {
        self.mru.retain(|p| p != path);
        self.mru.insert(0, path.to_owned());
        self.mru.truncate(8);
    }
}

/// The four columns of the log list, exactly as the original labels them.
pub const COLUMNS: [&str; 4] = ["Log Text", "Component", "Date/Time", "Thread"];

/// Methods the viewer calls; the free functions below hold the rules.
impl Settings {
    pub fn entry_passes(&self, entry: &Entry) -> bool {
        entry_passes(entry, self)
    }

    pub fn matches_highlight(&self, entry: &Entry) -> bool {
        matches_highlight(entry, self)
    }

    pub fn row_colors(
        &self,
        entry: &Entry,
        selected: bool,
    ) -> Option<(egui::Color32, egui::Color32)> {
        row_colors(entry, self, selected)
    }

    /// The columns a row is drawn with, in order: what the stored `ColumnState`
    /// (`0x140035e38`) shows, with `Hide details` (Ctrl+H) leaving only the Log Text.
    /// The clipboard text uses this same list - `sub_140003b98` walks the row's own
    /// column array, so hiding a column hides it from the copy too.
    pub fn shown_columns(&self) -> Vec<usize> {
        (0..COLUMNS.len())
            .filter(|i| {
                (*i == 0 || self.show_details) && self.column_state.get(*i).copied().unwrap_or(true)
            })
            .collect()
    }
}

/// All enabled rows must match, like the original's dialog text says ("Log statements
/// that do not meet all of the criteria will not be displayed"). The engine is
/// `sub_140003144`; entry+0x58 bit 1 is its "filtered out" flag.
pub fn entry_passes(entry: &Entry, s: &Settings) -> bool {
    text_ok(&s.filter_component, &entry.component)
        && text_ok(&s.filter_text, &entry.text)
        && thread_ok(&s.filter_thread, entry.thread)
        && time_ok(&s.filter_time, entry.when_ms)
}

fn on(row: &FilterRow) -> bool {
    row.enabled && !row.value.is_empty()
}

/// The clauses the original honours on each row: 1 contains, 2 does not contain,
/// 3 is equal to, 4 is not equal to for the two text rows; 3 and 4 for Thread; 3, 4,
/// 5 is before and 6 is after for Time.
pub const TEXT_CLAUSES: [Clause; 4] = [
    Clause::Contains,
    Clause::NotContains,
    Clause::Equal,
    Clause::NotEqual,
];
pub const THREAD_CLAUSES: [Clause; 2] = [Clause::Equal, Clause::NotEqual];
pub const TIME_CLAUSES: [Clause; 4] = [
    Clause::Equal,
    Clause::NotEqual,
    Clause::Before,
    Clause::After,
];

/// Entry text and Component (`sub_140003144`: the Component row is the clause at settings
/// +0x238 and the value at +0x240, read at 0x1400031f4 and 0x14000324a; the Log Text row is
/// +0x190 and +0x198, read around 0x14000337d). Both sides are copied into scratch buffers
/// and upper-cased, so the filter is always case-insensitive whatever the Highlight dialog
/// has ticked. Clause 1 = contains, 2 = does not contain, 3 = is equal to, 4 = is not equal
/// to; the same numbers mean something else on the Thread and Time rows.
fn text_ok(row: &FilterRow, got: &str) -> bool {
    if !on(row) {
        return true;
    }
    let got = got.to_lowercase();
    let want = row.value.to_lowercase();
    match row.clause {
        Clause::Contains => got.contains(&want),
        Clause::NotContains => !got.contains(&want),
        Clause::Equal => got == want,
        Clause::NotEqual => got != want,
        // A before/after clause on a text row is not compared: the entry stays visible.
        Clause::Before | Clause::After => true,
    }
}

/// Thread (clause at settings +0x2e0, read at 0x140003153, value at +0x2e8, read at
/// 0x14000316a): compared as a number — 0 when the entry has no thread — and only ever for
/// equality: clause 3 is "is equal to", anything else is "is not equal to".
fn thread_ok(row: &FilterRow, thread: Option<u32>) -> bool {
    if !on(row) {
        return true;
    }
    let Ok(want) = row.value.trim().parse::<u32>() else {
        return true;
    };
    let got = thread.unwrap_or(0);
    match row.clause {
        Clause::Equal => got == want,
        _ => got != want,
    }
}

/// Time (clause at settings +0x2f0, read at 0x140003190; the FILETIME subtraction at
/// 0x1400031a5): the entry's timestamp against the one in the row. An entry without
/// a timestamp is kept, as the original keeps it.
fn time_ok(row: &FilterRow, when_ms: Option<i64>) -> bool {
    if !on(row) {
        return true;
    }
    let Some(filter) = parse_time_filter(&row.value) else {
        return true;
    };
    let Some(entry_ms) = when_ms else {
        return true;
    };
    let (a, b) = match filter {
        (Some(absolute), _) => (entry_ms, absolute),
        // No date typed: compare the time of day only.
        (None, time_of_day) => (entry_ms.rem_euclid(86_400_000), time_of_day),
    };
    match row.clause {
        Clause::Before => a < b,
        Clause::After => a > b,
        Clause::Equal => a == b,
        Clause::NotEqual => a != b,
        Clause::Contains | Clause::NotContains => true,
    }
}

/// True when a highlight word matches. `sub_140003018` tests the word against the entry's
/// Log Text only — not the Component column — and upper-cases both sides unless "Match
/// case" (settings+0x128) is ticked. When the text does not match, the same function also
/// compares the entry's Thread with two ids derived from the word (`sub_140003738` →
/// `sub_1400035ec`, stored at settings+0x400 decimal and +0x404 hexadecimal): typing a
/// thread's number in the Highlight box colours the whole thread. A stored `0` never matches
/// (MECHANICS.md section 5).
pub fn matches_highlight(entry: &Entry, s: &Settings) -> bool {
    s.highlight_text.iter().any(|w| {
        !w.is_empty()
            && (if s.highlight_case_sensitive {
                entry.text.contains(w.as_str())
            } else {
                entry.text.to_lowercase().contains(&w.to_lowercase())
            } || thread_matches_word(entry.thread, w))
    })
}

/// The two ids the original derives from a highlight word (`sub_1400035ec` at `0x1400035ec`,
/// stored by `sub_140003738` at `0x140003738`) and then compares with the row's Thread: the
/// word read as a decimal number and read as a hexadecimal one. The word is scanned like the
/// original — an optional `0x` prefix, then hex digits, stopping at the first character that
/// is not one. The decimal reading survives only while the word stays pure decimal (no `0x`
/// prefix, no `a`-`f`); once a hex letter or the prefix appears the decimal slot is cleared
/// (`0x140003738`'s `cmp`/`mov` fall-through), exactly as the original zeroes settings+0x400.
fn thread_ids_of_word(word: &str) -> (u64, u64) {
    let chars: Vec<char> = word.chars().collect();
    let mut i = 0;
    let mut prefixed = false;
    if chars.len() >= 2 && chars[0] == '0' && (chars[1] == 'x' || chars[1] == 'X') {
        prefixed = true;
        i = 2;
    }
    let mut dec: u64 = 0;
    let mut hex: u64 = 0;
    let mut all_decimal = !prefixed;
    let mut any = false;
    while i < chars.len() {
        let v: u64 = match chars[i] {
            '0'..='9' => (chars[i] as u32 - '0' as u32) as u64,
            'a'..='f' => (chars[i] as u32 - 'a' as u32) as u64 + 10,
            'A'..='F' => (chars[i] as u32 - 'A' as u32) as u64 + 10,
            _ => break,
        };
        if !chars[i].is_ascii_digit() {
            all_decimal = false;
        }
        if all_decimal {
            dec = dec.saturating_mul(10).saturating_add(v);
        }
        hex = hex.saturating_mul(16).saturating_add(v);
        any = true;
        i += 1;
    }
    if !any {
        return (0, 0); // not a number at all: no thread test
    }
    (if all_decimal { dec } else { 0 }, hex)
}

/// True when the row's Thread equals the highlight word read as decimal or as hex.
fn thread_matches_word(thread: Option<u32>, word: &str) -> bool {
    let t = match thread {
        Some(t) => t as u64,
        None => return false,
    };
    let (dec, hex) = thread_ids_of_word(word);
    (dec != 0 && dec == t) || (hex != 0 && hex == t)
}

/// A Time filter value: `Some(absolute)` for `MM-DD-YYYY HH:MM:SS`, else a time of day.
fn parse_time_filter(v: &str) -> Option<(Option<i64>, i64)> {
    let v = v.trim();
    let (date, clock) = match v.split_once(char::is_whitespace) {
        Some((d, c)) => (Some(d), c),
        None => (None, v),
    };
    let mut it = clock.split(':');
    let h: i64 = it.next()?.parse().ok()?;
    let mi: i64 = it.next().unwrap_or("0").parse().ok()?;
    let se: i64 = it.next().unwrap_or("0").parse().ok()?;
    let time_of_day = h * 3_600_000 + mi * 60_000 + se * 1_000;
    let absolute = date.and_then(crate::parser::parse_date).map(|(mo, d, y)| {
        crate::parser::days_from_civil(y as i64, mo as i64, d as i64) * 86_400_000 + time_of_day
    });
    Some((absolute, time_of_day))
}

/// Row colours, from the original's custom draw (`sub_140004ad8` at 0x140004de0):
pub fn row_colors(
    entry: &Entry,
    s: &Settings,
    selected: bool,
) -> Option<(egui::Color32, egui::Color32)> {
    if selected {
        return None;
    }
    if entry.highlighted {
        // The original painted COLOR_WINDOWTEXT (black) on the highlight colour. That is
        // only readable on a light one, so the text now follows the colour's brightness:
        // the default FFFF00 still gets black, exactly as the original.
        let bg = highlight_rgb(s);
        return Some((
            bg,
            if is_light(bg) {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            },
        ));
    }
    match entry.severity {
        Severity::Error => Some((
            egui::Color32::from_rgb(255, 0, 0),
            egui::Color32::from_rgb(255, 255, 0),
        )),
        Severity::Warning => Some((egui::Color32::from_rgb(255, 255, 0), egui::Color32::BLACK)),
        Severity::Info => None,
    }
}

/// Rough perceived brightness, so text on a highlight colour typed by the person is never
/// the same colour as its background.
fn is_light(c: egui::Color32) -> bool {
    (c.r() as u32 * 299 + c.g() as u32 * 587 + c.b() as u32 * 114) / 1000 > 127
}

/// The stored highlight colour, as `RRGGBB`.
pub fn highlight_rgb(s: &Settings) -> egui::Color32 {
    match normalize_hex(&s.highlight_color) {
        Some(hex) => {
            let v = u32::from_str_radix(&hex, 16).unwrap_or(0xFF_FFFF);
            egui::Color32::from_rgb(
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
            )
        }
        None => egui::Color32::YELLOW,
    }
}

/// Parses a hex colour typed by the user into RRGGBB text.
pub fn normalize_hex(input: &str) -> Option<String> {
    let h = input.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    if h.len() != 6 {
        return None;
    }
    Some(format!("{v:06X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, thread: Option<u32>) -> Entry {
        let mut e = Entry::new(text);
        e.thread = thread;
        e
    }

    fn hl(words: &[&str]) -> Settings {
        let mut s = Settings::default();
        s.highlight_text = words.iter().map(|w| w.to_string()).collect();
        s
    }

    #[test]
    fn a_decimal_highlight_word_matches_the_same_thread() {
        // `sub_1400035ec` reads "6580" as decimal AND hex; the decimal reading hits thread 6580.
        assert!(matches_highlight(
            &entry("unrelated text", Some(6580)),
            &hl(&["6580"])
        ));
    }

    #[test]
    fn a_hex_highlight_word_matches_by_its_hex_value() {
        // 0x19B4 = 6580. The `a`-`f` letters clear the decimal slot, hex survives.
        assert!(matches_highlight(
            &entry("nothing", Some(6580)),
            &hl(&["19B4"])
        ));
        assert!(matches_highlight(
            &entry("nothing", Some(6580)),
            &hl(&["0x19B4"])
        ));
    }

    #[test]
    fn a_pure_decimal_word_also_offers_its_hex_reading() {
        // "25" survives as decimal 25 and hex 0x25 = 37, so both threads light up.
        assert!(matches_highlight(&entry("x", Some(25)), &hl(&["25"])));
        assert!(matches_highlight(&entry("x", Some(37)), &hl(&["25"])));
    }

    #[test]
    fn non_numeric_and_unmatched_words_never_hit_the_thread() {
        assert!(!matches_highlight(
            &entry("nothing", Some(6580)),
            &hl(&["error"])
        ));
        assert!(!matches_highlight(
            &entry("nothing", Some(6580)),
            &hl(&["999"])
        ));
        // a row with no thread never matches a numeric word.
        assert!(!matches_highlight(&entry("nothing", None), &hl(&["6580"])));
    }

    #[test]
    fn the_word_can_still_match_the_text_alongside_the_thread() {
        // text match still wins when the thread is different.
        assert!(matches_highlight(
            &entry("DISK full", Some(1)),
            &hl(&["disk"])
        ));
    }

    #[test]
    fn a_settings_file_that_is_not_settings_falls_back_instead_of_stopping() {
        // Whatever a person, a full disk or a power cut leaves in the file, `load` owes them a
        // window with defaults, not a panic before the first frame is drawn.
        let good = serde_json::to_vec(&Settings::default()).unwrap();
        assert!(Settings::from_bytes(&good).is_some());
        for cut in 0..good.len() {
            let _ = Settings::from_bytes(&good[..cut]);
        }
        // An empty object or an empty sequence is every field at its default, which is the same
        // answer as no file at all, so the person gets defaults either way.
        assert_eq!(Settings::from_bytes(b"[]"), Some(Settings::default()));
        assert_eq!(Settings::from_bytes(b"{}"), Some(Settings::default()));
        // Unknown keys are ignored rather than refused: the file this program reads may hold
        // settings belonging to an older or newer build, and losing the person's highlights over
        // a key nobody recognises would be the worse answer.
        assert_eq!(
            Settings::from_bytes(r#"{"a_key_from_another_build": null}"#.as_bytes()),
            Some(Settings::default())
        );
        // A known key with the wrong type is refused outright, so `load` hands over defaults
        // instead of half a file the person did not ask for.
        for junk in [
            "",
            " ",
            "{",
            "}",
            "null",
            "0",
            "\"a string\"",
            r#"{"theme": 3}"#,
            r#"{"update_interval_ms": "often"}"#,
            "\u{fffe}not json at all\u{0000}",
        ] {
            assert_eq!(Settings::from_bytes(junk.as_bytes()), None, "{junk:?}");
        }
        // And a real key keeps its value, so the fallback above is not simply reading nothing.
        let read = Settings::from_bytes(r#"{"update_interval_ms": 250}"#.as_bytes()).unwrap();
        assert_eq!(read.update_interval_ms, 250);
    }

    #[test]
    fn a_short_column_list_is_completed_rather_than_left_to_panic() {
        // `{}` and a truncated list both parse, so the list arrives at whatever length the file
        // had. Preferences reads one entry per column name, so a short list used to close the
        // program when the dialog was opened - from a file written by an older build, or one edit
        // too many in a text editor.
        for json in [r#"{"column_state": []}"#, r#"{"column_state": [true]}"#] {
            let settings = Settings::from_bytes(json.as_bytes()).unwrap();
            assert_eq!(settings.column_state.len(), COLUMNS.len(), "{json}");
            assert!(settings.column_state[COLUMNS.len() - 1], "{json}");
        }
        // The list a person chose is kept as they chose it.
        let settings =
            Settings::from_bytes(r#"{"column_state": [true, false, true, false]}"#.as_bytes())
                .unwrap();
        assert_eq!(settings.column_state, vec![true, false, true, false]);
    }

    // --- property tests (issue 8) ---
    //
    // `settings.json` is read before there is a window to complain in, and the file is the kind a
    // person edits in Notepad at 2am: wrong type, half written, from a build that had four settings
    // and now has six. Random bytes cover the corruption; the shaped document below covers the
    // class random bytes almost never produce, which is valid JSON whose values are wrong.
    use quickcheck::{Arbitrary, Gen};

    /// The real key names, so a generated document can disagree with the struct the way a hand edit
    /// does rather than merely being noise.
    const KEYS: &[&str] = &[
        "theme",
        "update_interval_ms",
        "refresh_interval_lines",
        "highlight_text",
        "highlight_case_sensitive",
        "highlight_color",
        "filter_text",
        "filter_component",
        "filter_thread",
        "filter_time",
        "column_state",
        "print_column",
        "print_orientation",
        "find_text",
        "last_directory",
        "ignore_existing_lines",
        "check_for_updates",
        "update_last_check",
        "mru",
        "show_info_pane",
        "show_details",
    ];

    /// A JSON value of any shape, to a depth of three. Deeper than that and the recursion is the
    /// interesting part, not the settings file.
    fn any_value(g: &mut Gen, depth: u8) -> serde_json::Value {
        use serde_json::Value as V;
        let n = 8 - u8::from(depth > 2) * 3;
        match u8::arbitrary(g) % n {
            0 => V::Null,
            1 => V::Bool(bool::arbitrary(g)),
            2 => V::Number(i64::arbitrary(g).into()),
            3 => V::String(String::arbitrary(g)),
            4 => V::Array(Vec::new()),
            5 => V::Array(
                (0..u8::arbitrary(g) % 6)
                    .map(|_| any_value(g, depth + 1))
                    .collect(),
            ),
            6 => {
                let mut m = serde_json::Map::new();
                for key in ["clause", "text", "on", "value"] {
                    m.insert(key.to_owned(), any_value(g, depth + 1));
                }
                V::Object(m)
            }
            _ => V::Array(
                (0..u8::arbitrary(g) % 6)
                    .map(|_| V::Bool(bool::arbitrary(g)))
                    .collect(),
            ),
        }
    }

    /// A document with the settings file's key names and arbitrary values.
    #[derive(Clone, Debug)]
    struct CorruptDoc(serde_json::Value);

    impl Arbitrary for CorruptDoc {
        fn arbitrary(g: &mut Gen) -> Self {
            let mut map = serde_json::Map::new();
            for key in KEYS {
                if bool::arbitrary(g) {
                    map.insert((*key).to_owned(), any_value(g, 0));
                }
            }
            CorruptDoc(serde_json::Value::Object(map))
        }
    }

    /// Every setting the program reads after loading, run over whatever the file turned into. A
    /// length that is wrong is a panic in Preferences, which is the failure this is here to catch.
    fn reads_cleanly(settings: &Settings) -> bool {
        let shown = settings.shown_columns();
        let entry = entry("failed to copy", Some(1234));
        let _ = settings.entry_passes(&entry);
        let _ = settings.matches_highlight(&entry);
        let _ = settings.row_colors(&entry, false);
        let _ = highlight_rgb(settings);
        settings.clone().touch_mru("C:\\x\\smsts.log");
        !shown.is_empty() || settings.column_state.iter().all(|c| !c)
    }

    #[test]
    fn a_settings_file_of_any_bytes_falls_back_rather_than_stopping_the_window() {
        fn prop(bytes: Vec<u8>) -> bool {
            match Settings::from_bytes(&bytes) {
                // Nothing to check beyond having got here: a panic fails the test by itself.
                None => true,
                Some(settings) => reads_cleanly(&settings),
            }
        }
        quickcheck::QuickCheck::new()
            .tests(3_000)
            .quickcheck(prop as fn(Vec<u8>) -> bool);
    }

    #[test]
    fn a_valid_json_document_of_wrong_values_still_leaves_a_usable_settings_file() {
        fn prop(CorruptDoc(value): CorruptDoc) -> bool {
            let text = serde_json::to_string(&value).expect("a value that serialises");
            match Settings::from_bytes(text.as_bytes()) {
                // Rejected as not settings: the caller's defaults take over.
                None => true,
                Some(settings) => {
                    // The one invariant every reader after this relies on, and the reason the list
                    // is normalised at the door rather than guarded in each reader.
                    settings.column_state.len() == COLUMNS.len() && reads_cleanly(&settings)
                }
            }
        }
        quickcheck::QuickCheck::new()
            .tests(3_000)
            .quickcheck(prop as fn(CorruptDoc) -> bool);
    }

    #[test]
    fn what_the_program_writes_it_reads_back_except_for_a_column_list_it_has_to_complete() {
        // `save` then `load` is the whole point of the file, so the only thing reading it back may
        // change is the length of the column list, and only to the number of columns.
        fn prop(columns: Vec<bool>, words: Vec<String>, recent: Vec<String>) -> bool {
            let mut settings = Settings::default();
            settings.column_state = columns.clone();
            settings.highlight_text = words;
            settings.mru = recent;
            let json = serde_json::to_vec_pretty(&settings).expect("settings serialise");
            let mut want = columns;
            want.resize(COLUMNS.len(), true);
            settings.column_state = want;
            Settings::from_bytes(&json) == Some(settings)
        }
        quickcheck::QuickCheck::new()
            .tests(2_000)
            .quickcheck(prop as fn(Vec<bool>, Vec<String>, Vec<String>) -> bool);
    }
}
