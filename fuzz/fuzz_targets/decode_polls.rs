#![no_main]

use libfuzzer_sys::fuzz_target;
use osdfollow::parser::{Encoding, decode, decode_finished};

// A file read in two polls must say what the same file says read once. The split point comes from
// the input itself, so the fuzzer can look for the boundaries that matter - inside a byte order
// mark, between the two bytes of a UTF-16 unit, between the halves of a surrogate pair, between an
// illegal run and the character that follows it - instead of leaving it to a fixed set of cuts.
///
// This is the property the two decoder fixes rest on, written where a mutation can chase it.
fuzz_target!(|data: &[u8]| {
    let mut whole_encoding = Encoding::Unknown;
    let (mut whole, tail) = decode(data, &mut whole_encoding);
    // Opening a file reads it once: whatever it ends on unfinished is settled there and then.
    whole.push_str(&decode_finished(tail, whole_encoding));

    let cut = if data.is_empty() {
        0
    } else {
        data[0] as usize % (data.len() + 1)
    };
    let mut polled = Encoding::Unknown;
    let (mut text, mut carry) = decode(&data[..cut], &mut polled);
    carry.extend_from_slice(&data[cut..]);
    let (rest, tail) = decode(&carry, &mut polled);
    text.push_str(&rest);
    text.push_str(&decode_finished(tail, polled));

    assert_eq!(text, whole, "two polls said something different");
    assert_eq!(
        polled, whole_encoding,
        "two polls disagreed on the encoding"
    );
});
