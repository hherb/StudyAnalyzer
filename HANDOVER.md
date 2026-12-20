# HANDOVER

_Last updated: 2026-12-20 (this session: the re-pin to bmlib PR #938's
merge; bmlib PR #941, open, for bmlib #931 and #932; the hand checks moved
to `docs/HAND-CHECKS.md`). Earlier sessions are in git history._

Working notes: what is in flight, what is next and what the maintainer
owes. The calls later work builds on are in `docs/DECISIONS.md` (read it
before changing any of them); planned work not yet started is in
`ROADMAP.md`; the hand checks no agent can run are in `docs/HAND-CHECKS.md`.
Each merged phase's full notes are in git history (this file before
2026-11-14) and in its plan's *Changed while building* / *As built*.

---

## State

- On GitHub at `hherb/StudyAnalyzer` (public, AGPL-3.0). The design
  (`docs/superpowers/specs/2026-10-21-studyanalyzer-design.md`) is still
  marked *draft for approval*.
- **Phase 1 is done** (every bmlib item of spec §7 and item 11, last merged
  2026-10-31 as bmlib PR #586, in bmlib 0.12.0 / Rust crate 0.3.0).
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `35297e37`, bmlib
  PR #938's merge (2026-12-20, the maintainer's calls of 2026-12-19). Since
  the last pin (`82cdf813`, PR #217) it brings, in the Transparency tab's
  IDs (a stored run is read again by bmlib each time, so its view follows):
  - an EU CT number under its own word (`EU CT`, `EU-CT`, `EUCT`, `CTIS`),
    its three-group form too (#926);
  - a typographic dash in an ID reads as `-` (#927), and a ChiCTR ID stops
    at a dash after its number, so `ChiCTR2000029308—the` gives
    `ChiCTR2000029308` (the review of #938);

  and in citations made from now on (a stored citation keeps its span):
  - `find_passage` takes a quoted phrase inside a run of Han: an edge beside
    a character of a script written without spaces cuts nothing (#935).

  What each pin brought: `git log -p Cargo.toml` and this file's history.
- A stored PDF text older than `pdf-7` (bmlib #636) or Markdown text older
  than `markdown-2` re-derives on its next open unless something points
  into it (`open::has_dependents`: a conversation turn, a citation of any
  tab, or a mark of the reader's appraisal).
- **Merged** (design and plan of each in `docs/superpowers/`, its calls in
  `docs/DECISIONS.md`; the PRs in `git log`): phase 2 (2a–2d); phase 3, the
  shared paper library; the PRISMA 2020 tab (v0.2.0, PR #158, the first
  tagged release, an unsigned macOS `.dmg`); the Evidence weight tab with
  its blinded appraisal, reviewers and export (runs are kept as made, never
  re-judged; the RoB 2 guidance PDF in `docs/smokescreens/private/` is CC
  BY-NC-ND and never committed); the Overview's radars, retraction and
  transparency axes; run progress bars; the Transparency tab; the reviews'
  follow-ups (#189 to #206); and the re-pins to bmlib up to #938 (PR #219).
  Their hand checks are owed (`docs/HAND-CHECKS.md`).

## Next

1. **Re-pin to bmlib PR #941's merge** (open; #931 and #932 on the
   maintainer's calls of 2026-12-20, `pdf-8`): a Chinese or Japanese PDF
   title is read, and the full-text check's heading rule takes headings in
   German, French, Spanish, Portuguese, Italian, Dutch, Polish, Russian,
   Chinese and Japanese (it holds for 7,051 of the 16,207 non-English
   papers bmlib measured in 13 PMC open-access packages, against 113).
   Stored PDF texts nothing points into re-derive on their next open. Our
   workspace passes on its head (core 966 and 1 ignored, src-tauri 133; a
   pin not committed). Left for the maintainer's call: **bmlib #940** (a
   Greek, Cyrillic or Hangul PDF title still reads as wordless).
2. **The maintainer's pick from ROADMAP** (*Later*, or the Evidence weight
   tab's step 5): no review follow-up with code to write is left. **#189**
   keeps one item: a 3xx from the export URL, unconfirmed (the retraction
   hand check's first download would show it). **#195** keeps what needs a
   call or has no use yet: an unreadable earlier run opened from the
   history shows the error banner, not the tab's held-apart note;
   `check_shape` goes by today's statements (due when a prompt version adds
   one); a second `open` resolving before the first's automatic run
   (nothing reaches it today). That a newer build's run reads *earlier
   prompt* stays (the maintainer's call, 2026-12-11).
3. **The appraisal's hand check** (owed, `docs/HAND-CHECKS.md`). The main
   design's phase 4 (mobile) must also check marking a sentence by touch on
   a phone: it likely catches only the first word (`touchend` at the
   long-press lift).
4. **Phase 3 steps 3 and 4** (MedicalFactChecker on macOS, lite PRs #787,
   #793, #804, #805; *Open in StudyAnalyzer*, lite PR #809) are merged in
   bmlibrarian_lite; their click-throughs are owed in lite's HANDOVER, with
   leftovers lite #796, #797, #799, #803. Lite's desktop (#789) and Android
   (#790) follow. The paper card's *Open in StudyAnalyzer* button is left
   for later (the maintainer's call).
5. **The consent text**: the maintainer edits `config::CONSENT_TEXT`,
   bumping `CONSENT_VERSION`, before the first real export; the **senior
   reviewer app** that reads the files is a project of its own (Python,
   bmlib's reader).
6. **What a page cut short should be** (**bmlib #605**, the maintainer's
   call; today a notice).
7. **#31**: of its two Dependabot alerts only `glib` is left (waits on
   Tauri 3); GitHub withdrew the one on `deepmerge`. The newer `vite` and
   `cookie` alerts were fixed in PR #214.
8. **Open issues.** bmlib's are in ROADMAP (*Phase 1*); the nearest are
   **#651** and **#577** (point 3). #686 is in the pin (check the Windows
   key item's naming on Windows). Ours: **#70** (memory at the cap, phase
   4), **#74** (iOS keyring, a bmlib change for phase 4). A Svelte component
   documents itself in a `/** … */` at the top of its script (#14).

## Owed by the maintainer

The hand checks (the Overview, Transparency, Evidence weight, PRISMA and
PICO tabs, the appraisal, reviewers and export, the paper library, the
hand-off and phase 2's click-throughs) are in
[docs/HAND-CHECKS.md](docs/HAND-CHECKS.md). The decisions and sign-offs:

- **Edit the consent text** (`config::CONSENT_TEXT`, the design §5 draft)
  before the first real export, and bump `CONSENT_VERSION` with it (any
  change to the text does).
- **Sign off two calls of 4b against the design's letter** (DECISIONS,
  *Evidence weight reviewers*): *Switch* waits for a run (design §3 lets the
  run go on), and a reviewer lists a paper's unpaired runs once any run of
  that paper was shown to them (design §4.3 says only those shown to them).
- **Sign off:** compare shows the open revision by default while one is
  open; design §6 says the first record (DECISIONS, *Evidence weight
  appraisal*).
- **Point `/nextsession` and `/fixall` at `docs/DECISIONS.md`** (PR #161's
  review): both skills name only HANDOVER and ROADMAP. And point
  `/finalcheck`'s step 4 and `CLAUDE.md`'s *State of the repository* at
  `docs/HAND-CHECKS.md` (PR #219's review): step 4 still files
  click-throughs in HANDOVER's *Owed by the maintainer*. Left to you, as
  these are the agent's own instructions.
- **Approve the design**, or note what changes.
- **Decide bmlib #528 and #529** (not hit by plan 2b Task 4's measurement;
  `find_passage`: a superscript digit vs a plain one, and a quote whose
  seeds are all too common). Both touch how citations get accepted (§6.3).
- **Decide: a hand-off arriving while Settings is open** waits until
  Settings is left (the plan said it would navigate away).
- **Decide bmlib #651**: whether the guard should catch a swap of named arms
  and a spelled-out number (then `MIN_QUOTE_SIMILARITY` can drop towards
  0.98 and keep dropped-word quotes). #647 (PICO records a refused quote's
  reason) landed in PR #105.
- **Decide** (one line each; the issue holds the argument): **#20** MuPDF's
  licence and store distribution (blocks store submission only); **bmlib
  #560** how strict `assess_full_text` is (moves the shared fixture);
  **bmlib #561** should Rust's `chat()` retry as Python's SDKs do.
- **Decide how large `num_ctx` is on Ollama**: 2b sends the running window,
  often the model's full 131072, so a large local model may fail to load or
  spill to CPU. Sizing it from the prompt estimate could undercount (CJK,
  dense notation) and let Ollama cut the paper silently. Check it in the
  click-through first.
