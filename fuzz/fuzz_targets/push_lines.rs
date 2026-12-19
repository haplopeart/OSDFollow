#![no_main]

use libfuzzer_sys::fuzz_target;
use osdfollow::parser::LineAccumulator;

// The shape the follow reader uses: a line at a time as newlines arrive, then a flush when the file
// stops growing. `parse_log` feeds whole files; this one drives the accumulator's state machine
// directly, which is where a half-open `<![LOG[` entry either closes or does not.
fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut acc = LineAccumulator::new();
    for (i, line) in text.split('\n').enumerate() {
        let _ = acc.push(line.strip_suffix('\r').unwrap_or(line), i + 1);
    }
    let _ = acc.finish();
    // A second flush has nothing left to say. If it produced an entry again, the reader's next poll
    // would show that entry twice, which is the class of mistake the state machine is easy to make.
    assert!(
        acc.finish().is_none(),
        "the accumulator produced an entry twice from one flush"
    );
});
