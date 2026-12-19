# research/

Working notes from the reverse-engineering pass that produced OSDFollow, kept so a future question
about a rule can be answered without re-opening the original.

| Path | What it is |
|---|---|
| `investigation.cany/investigation/` | the brief, the plan, `findings.md` (each finding with the address that proves it) and `handoff.md` — the traps: which file is actually the target, the em-dash gotcha, the substring-match gotchas |
| `investigation.cany/unknowns/` | questions the analysis could not settle; mirrored by `## Open questions` in [../MECHANICS.md](../MECHANICS.md) |
| `investigation.cany/annotations/` | annotations recorded against the analysed image, keyed by its sha256 |
| `checks/original/` | the shipped tool captured on the same logs, for side-by-side comparison |
| `checks/round-N/` | this rebuild on the same logs, per comparison round |
| `craft.json` | the project record of the tool that did the analysis: the original brief and each round's verdict |

**Deliberately not in the repository:** `investigation.cany/evidence/`, `investigation.cany/journal/`
and the tool's own run state are listed in [../.gitignore](../.gitignore). The evidence files are
verbatim decompiler pseudocode read out of Microsoft's proprietary `cm_x64_378880.exe` (sha256
`a92ab288…8e52b`). [../MECHANICS.md](../MECHANICS.md) already cites the string address or the
instruction behind every rule, which is what supports a claim; the dumps would add bulk and an
exposure the written analysis does not carry. They remain on the machine that did the work.

Machine-specific paths in the committed captures were replaced with `C:\Users\<user>`. No username,
hostname or address appears in this repository.
