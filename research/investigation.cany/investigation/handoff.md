# Handoff

# Handoff

OSDFollow (app/) mirrors Microsoft CMTrace, rebuilt in Rust + eframe/egui. Every rule is cited in app/MECHANICS.md by function address; app/mechanics.json (version 1) is the machine-readable sheet app/src/check.rs measures against.

THIS SESSION (2026-12-19, independent re-verification — the instruction asked to decompile and apply real values):
- Deep mode was on but the session had only the .msc text file open. Re-opened the carved 64-bit payload via core_target_open (C:/Users/<user>/AppData/Local/Temp/opencode/cm_x64_378880.exe, sha256 a92ab288...8e52b -> t_a92ab2881b38). native_strings_find confirmed EVERY cited address live (markers, failover x3, Update Interval + 500ms msg, Highlight Color/Text, ColumnState, Trace32 key, Courier New, thread=%lu template, the merge message x3, the Elapsed-time string at 0x14005fa9e still 0 code refs).
- native_function_pseudocode (Ghidra 12.1.4, live) read and confirmed: reader sub_140005878 first-line format state markup=2/legacy=0/plain=1 with $$< SUBSTRING detection (DAT_14003592c = 24 24 3c) and plain raising the merge dialog; dispatcher sub_140002ea4 0->legacy/2->markup/else verbatim with plain keyword chain; legacy sub_1400022bc keyword chain; markup sub_1400028ec fail-on-first-99-lowercased; highlight sub_140003018 + sub_1400035ec/sub_140003738 thread=dec(+0x400)|hex(+0x404), decimal cleared by a hex letter/0x prefix. Result: the MECHANICS.md rules and the source (parser.rs, settings.rs) already match the shipped code exactly. NO code change was needed or made — changing already-correct code would be a regression. fnd_34 records it.
- Rebuilt: cargo build clean; cargo test 28 passed; cargo run -- --mechanics-check shots/mechanics-check.json -> exit 0, 106/125 measured, 92 match, 0 differ, 0 unknown. The 27 unmeasured rows are the person-only click-through values (already assigned to them).

TRAPS AND STATE:
- Target is the carved 64-bit payload C:/Users/<user>/AppData/Local/Temp/opencode/cm_x64_378880.exe (sha256 a92ab288...8e52b) = t_a92ab2881b38. C:/Windows/System32/CMTrace.exe is only a loader. Full decompile folder C:/Users/<user>/AppData/Local/Temp/opencode/cmtrace_decomp/ (714 files) is a fast grep for any offset question.
- tools.rea.* may be dead (Ghidra Java probe). The tools["craft-anything"] native_function_pseudocode / native_strings_find / native_bytes_find / native_xrefs_list path WORKS and returns engine=ghidra 12.1.4. Pseudocode is at result.pseudo_code. native_strings_find("$") can miss a 3-byte data string; use native_bytes_find to read marker bytes.
- A probe that reports 'differs' is usually a bad fixture: read the rule in MECHANICS.md first.
- Never run the elevation rows: they would pop a UAC prompt. check.rs never runs them.
- handoff.md cannot be edited with the edit tool; use core_handoff_write.

STILL UNVERIFIED: the harness 'mechanics' check only credits its own runtime measurement and reportedly does not run it; the artifact that matters is app/shots/mechanics-check.json exit 0. The 27 person-only rows live in app/shots/click-through.md.

NEXT (person): click through app/shots/click-through.md on Windows with both programs; exercise macOS/Linux/BSD elevation prompts on their own hardware. NEXT (CI): GitHub headless gate = 'cargo build --release; cargo test --release; cargo run --release -- --mechanics-check shots/mechanics-check.json' (no window, no rights, exit 0). NEXT (only if asked): the settings+0x7c==1 single-column copy mode is understood (fnd_33) but not rebuilt (no UI found for it); and what feeds the Elapsed-time status sentence is still unattributed (fnd_31).
