#![no_main]

use libfuzzer_sys::fuzz_target;

// Everything a file says once its bytes have been made into text. `Format::detect` picks the
// reader's branch from the first line, so a mutated seed reaches the markup parse, the legacy
// `$$<…>` parse and the plain-line parse without three separate targets.
fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    for entry in osdfollow::parser::parse_all(&text) {
        // The one promise the reader makes about its output: a physical line is cut to the original's
        // cap, and only a multi-line entry may be longer.
        if !entry.text.contains('\n') {
            assert!(
                entry.text.chars().count() <= 8_192,
                "the line cap leaked: {} characters",
                entry.text.chars().count()
            );
        }
    }
});
