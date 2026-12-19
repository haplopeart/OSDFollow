//! The half of OSDFollow that does not need a window: how a log's bytes become entries, what the
//! settings file holds, how a synthetic log is generated, and the locale calls behind the Date/Time
//! column.
//!
//! They are a library target for one reason: `cargo fuzz` cannot link against a `[[bin]]`, so while
//! everything lived in `src/main.rs` the attack surface this program has - opening a file from an
//! incident bundle or a forum post - could only be tested from inside the crate (issue 8). The
//! binary still owns the app: none of these modules refer to it, which is what makes the split
//! honest rather than a place for app code to drift.
//!
//! Nothing here is public API for other crates. It is public because a fuzz target in a separate
//! package has to reach it.

// The same two allowances `src/main.rs` makes, for the same reasons: a check that builds a `Settings`
// by taking the defaults and changing one field is the clearest way to say "only this filter row is
// on", and a timestamp stamp is a six-number tuple the original agrees on. They were allowed at the
// root of the binary crate; the modules they apply to live here now.
#![allow(clippy::field_reassign_with_default, clippy::type_complexity)]

pub mod locale;
pub mod parser;
pub mod settings;
pub mod testlog;
