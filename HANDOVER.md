# HANDOVER

_Last updated: 2026-12-24 (this session: the re-pin to bmlib PR #951's merge
commit, with its review round; bmlib #528 fixed in bmlib PR #953). Earlier
sessions are in git history._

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
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `a5250476`, bmlib
  `main` at PR #951's merge. It holds bmlib #950, by the maintainer's call of
  2026-12-23 (the issue's option 3):
  - **a quote that starts just past a negation and reads as a whole sentence
    is refused** (*Prespecified ... adverse events ... were observed in either
    group.*, where the trial says *No prespecified ...*, **was cited as
    found**). It reads as a sentence when it ends on a full stop or opens with
    a capital the paper does not have there. The same quote with a comma
    dropped is refused too;
  - a clause quoted without either sign is still cited (*did not*
    `<q>differ significantly between the groups</q>`). **The cost: with its
    closing full stop it is refused**, shown in the chat as *adds or drops a
    negation; closest match 100.00 %*. So is one that ends on the answer's own
    full stop where the paper's sentence goes on (American punctuation puts it
    inside the quote marks). **Not measured**: how often a real answer does
    either. Of the 121 quotes labelled before, 45 are exact matches and none
    of those starts past a negation, so no earlier verdict changed;
  - **new since the last pin** (`016230cf`; PR #951's review): an ellipsis at
    a quote's end no longer counts as its full stop, so a long clause quoted
    from past a *not* and ending in `…` or `...` is cited again (measured on
    both pins at 0.98); one that opens with a capital the paper lacks there is
    still refused. Only the run tabs (PICO, PRISMA, Evidence weight,
    Transparency) were hit: the chat strips such an ellipsis first
    (`answer::clean_quote`);
  - the chat's note now reads *1 quote could not be cited from the paper* (it
    said *found in*, untrue of a verbatim quote the guard refuses);
  - **not covered**: a negation further off (*No such ...*), a quote that
    opens on a digit or on a word the paper capitalises too and has no full
    stop, and the same at a quote's end (*... increased* from *... increased
    less*). bmlib's DECISIONS has the list.

  Unchanged: an article for a negation at a quote's start is refused (bmlib
  #949); a word replaced at a quote's very start or end is refused; Chinese
  and Japanese have word lists, **not measured on real papers** (a character
  that refuses too often shows as a refused quote with its reason); Thai,
  Lao, Khmer and Myanmar refuse any changed letter; a quote in `“…”` from a
  model that ignores `<q>` is not looked up in Chinese or Japanese (**#224**).
  A quote cited before keeps its stored citation: nothing re-checks one.

  All 126 labelled quotes are judged as labelled (five are new, for #950; one
  of them is the clause with its full stop, labelled as the cost). The highest
  reject the guard does not name is 0.9764 again (a table row with a column
  header inserted), under the 0.98 threshold.

  What each pin brought: `git log -p Cargo.toml` and this file's history.
- A stored text older than `pdf-9`, `jats-7` or `markdown-2` re-derives on
  its next open unless something points into it (`open::has_dependents`: a
  conversation turn, a citation of any tab, or a mark of the reader's
  appraisal).
- **Merged** (design and plan of each in `docs/superpowers/`, its calls in
  `docs/DECISIONS.md`; the PRs in `git log`): phase 2 (2a–2d); phase 3, the
  shared paper library; the PRISMA 2020 tab (v0.2.0, PR #158, the first
  tagged release, an unsigned macOS `.dmg`); the Evidence weight tab with
  its blinded appraisal, reviewers and export (runs are kept as made, never
  re-judged; the RoB 2 guidance PDF in `docs/smokescreens/private/` is CC
  BY-NC-ND and never committed); the Overview's radars, retraction and
  transparency axes; run progress bars; the Transparency tab; the reviews'
  follow-ups (#189 to #206); and the re-pins to bmlib up to #951. Their
  hand checks are owed (`docs/HAND-CHECKS.md`).

## Next

1. **Re-pin to bmlib PR #953's merge commit** once it is merged (#528: a quote
   writing the paper's `10³` as `103` is refused as a changed number; no
   labelled quote moves). Then **the maintainer's pick from ROADMAP**
   (*Later*, or the Evidence weight tab's step 5): no review follow-up with
   code to write is left. **#189** keeps one item: a 3xx from the export URL,
   unconfirmed (the retraction hand check's first download would show it).
   **#195** keeps what needs a call or has no use yet: an unreadable earlier
   run opened from the history shows the error banner, not the tab's
   held-apart note; `check_shape` goes by today's statements (due when a
   prompt version adds one); a second `open` resolving before the first's
   automatic run (nothing reaches it today). That a newer build's run reads
   *earlier prompt* stays (the maintainer's call, 2026-12-11).
2. **The appraisal's hand check** (owed, `docs/HAND-CHECKS.md`). The main
   design's phase 4 (mobile) must also check marking a sentence by touch on
   a phone: it likely catches only the first word (`touchend` at the
   long-press lift).
3. **Phase 3 steps 3 and 4** (MedicalFactChecker on macOS, lite PRs #787,
   #793, #804, #805; *Open in StudyAnalyzer*, lite PR #809) are merged in
   bmlibrarian_lite; their click-throughs are owed in lite's HANDOVER, with
   leftovers lite #796, #797, #799, #803. Lite's desktop (#789) and Android
   (#790) follow. The paper card's *Open in StudyAnalyzer* button is left
   for later (the maintainer's call).
4. **The consent text**: the maintainer edits `config::CONSENT_TEXT`,
   bumping `CONSENT_VERSION`, before the first real export; the **senior
   reviewer app** that reads the files is a project of its own (Python,
   bmlib's reader).
5. **What a page cut short should be** (**bmlib #605**, the maintainer's
   call; today a notice).
6. **#31**: of its two Dependabot alerts only `glib` is left (waits on
   Tauri 3); GitHub withdrew the one on `deepmerge`. The newer `vite` and
   `cookie` alerts were fixed in PR #214.
7. **Open issues.** bmlib's are in ROADMAP (*Phase 1*); the nearest is
   **#577** (point 3). #686 is in the pin (check the Windows key item's
   naming on Windows). Ours: **#224** (a Chinese or Japanese quote in `“…”`
   is never looked up; needs the maintainer's floor), **#70** (memory at the
   cap, phase 4), **#74** (iOS keyring, a bmlib change for phase 4). A Svelte
   component documents itself in a `/** … */` at the top of its script (#14).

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
- **Decide bmlib #952**: the JATS and HTML readers print `10<sup>3</sup>` as
  `103`, in what the reader sees and what the model is given, in at least 780
  of 4,990 JATS articles surveyed (HTML not measured). Fixing it moves the
  canonical text: a stored paper re-derives on its next open, but one with a
  conversation, a citation or an appraisal mark keeps `103`.
- **Confirm bmlib PR #953's rule goes one way** (your call of 2026-12-24 was
  both ways): `10³` quoted for a paper's `103` stays cited, since our readers
  usually lost the exponent (#952).
- **Decide bmlib #529** (`find_passage`: a quote whose seeds are all too
  common is rejected; not hit by plan 2b Task 4's measurement). It touches how
  citations get accepted (§6.3).
- **Decide: a hand-off arriving while Settings is open** waits until
  Settings is left (the plan said it would navigate away).
- **Decide** (one line each; the issue holds the argument): **#20** MuPDF's
  licence and store distribution (blocks store submission only); **bmlib
  #560** how strict `assess_full_text` is (moves the shared fixture);
  **bmlib #561** should Rust's `chat()` retry as Python's SDKs do.
- **Decide how large `num_ctx` is on Ollama**: 2b sends the running window,
  often the model's full 131072, so a large local model may fail to load or
  spill to CPU. Sizing it from the prompt estimate could undercount (CJK,
  dense notation) and let Ollama cut the paper silently. Check it in the
  click-through first.
