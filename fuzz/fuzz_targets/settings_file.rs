#![no_main]

use libfuzzer_sys::fuzz_target;
use osdfollow::settings::{COLUMNS, Settings};

// `settings.json` is read before there is a window to say anything in, and the file is the kind a
// person edits by hand or a half-finished write leaves behind. Nothing in here may panic, and the
// one length every reader after it trusts has to hold.
fuzz_target!(|data: &[u8]| {
    let Some(settings) = Settings::from_bytes(data) else {
        return; // Not settings: the caller's defaults take over, which is a valid answer.
    };
    assert_eq!(
        settings.column_state.len(),
        COLUMNS.len(),
        "Preferences reads one entry per column name"
    );
    let entry = osdfollow::parser::Entry::new("failed to copy 0x1234");
    let _ = settings.shown_columns();
    let _ = settings.entry_passes(&entry);
    let _ = settings.matches_highlight(&entry);
    let _ = settings.row_colors(&entry, false);
});
