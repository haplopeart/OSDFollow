# Plan

1. [done] Confirm the current build still passes every check — build, screenshot, mechanics all green
2. [done] Close the click-through question the person said they will handle — marked resolved with their instruction
3. [done] Find what the two highlight thread boxes really are in the original — the highlight word parsed as a number (decimal +0x400, hex +0x404)
4. [done] Restore highlight-by-thread-number in the rebuild and test it — 5 unit tests + a measured match; 28 tests pass, --mechanics-check exit 0
5. [done] Write the finding into the mechanics sheet and notes — MECHANICS.md + mechanics.json updated with addresses; settings+0x7c closed
6. [done] Rebuild, re-measure and close the round — rebuild_check all pass; handoff written
