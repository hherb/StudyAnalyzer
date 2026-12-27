# HANDOVER

_Last updated: 2026-12-27 (this session: bmlib #954 built, bmlib PR #966,
open; before it v0.3.0 released, PRs #233 to #236 merged). Earlier sessions
are in git history._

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
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `8b7c326c`, bmlib
  `main` at PR #962's merge. **New since the last pin** (`0b384a3a`):
  - bmlib #957 (PR #961): a citation mark in raised digits hides no phrase from
    the RoB 2 domain 5 checks, so a quote that dates a plan (`fixed in 2019¹²`)
    now counts as one, and D5 may read milder on a text from JATS or HTML. A
    run made before this pin keeps what it stored. **Not measured** on real
    papers. We do not use bmlib's extractors, which changed too;
  - bmlib #958, its first option (PR #962): a reply that is refused and asked
    for again, and a failed RoB 2 domain, second look or escalation, are logged
    at WARNING. No tab shows anything new.

  From the pins before (bmlib #956, #952, #528, #950; DECISIONS, *Quotes*):
  - a quote that the Evidence weight tab's second look (RoB 2 domain 5) lost is
    kept with its reason, in the measurement's one block of lost quotes; a
    second look that says *found* with none of its quotes in the paper fails,
    and its error names each. **Not kept**: the quotes of an earlier reply that
    was asked for again (bmlib #958), and a quote that is in the paper beside
    *not found* (bmlib #960; decided, *Next*, point 1). **Listed twice**: a
    quote both looks lost. **Not seen on screen** (`docs/HAND-CHECKS.md`);
  - a `<sup>` or `<sub>` of digits in JATS or HTML is printed in Unicode's own
    characters (`10³`, `10⁻⁵`, `m²`, `H₂O`, a citation's `mortality.¹²`), for
    the reader and for the model (the maintainer's call of 2026-12-24). So the
    exponent guard below works on a text read from JATS or HTML too. The
    converters are `jats-8` and `html-2`: a stored text read from JATS or HTML
    re-derives on its next open, unless something points into it (below); that
    one keeps `103`, and a quote of `10³` from it is still cited. **Not
    converted**: a list (`1,2`), letters and decimals (`PM2.5`), MathML's
    `<msup>` (bmlib #174), and a PDF's raised digits, which reach the text as
    plain ones. **Open**: a quote that runs past a superscript citation mark
    without it is refused as a changed number (bmlib #954; its fix is open,
    *Next*, point 1). **Not seen on screen**: how the paper pane draws the
    raised and lowered digits (a hand check, `docs/HAND-CHECKS.md`);
  - a quote that runs the paper's exponent into its number (`103` for `10³`) is
    refused, shown as *changes a number; closest match 100.00 %*. The reverse,
    `10³` for a text that reads `103` (a PDF's, a MathML power, a text stored
    before `jats-8` or `html-2` that something points into), is cited. So are
    `m2` for `m²` and `10-3` for `10⁻³`;
  - a quote that starts just past a negation and reads as a whole sentence (a
    closing full stop, or a capital the paper lacks there) is refused, even
    verbatim. **The cost**: a clause quoted right (*did not* `<q>differ
    significantly between the groups.</q>`) is refused for its full stop.
    **Not measured**: how often a real answer does that;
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

  All 126 labelled quotes are judged as labelled (one of them is that clause
  with its full stop, labelled as the cost). The highest reject the guard does
  not name is 0.9764 (a table row with a column header inserted), under the
  0.98 threshold.

  What each pin brought: `git log -p Cargo.toml` and this file's history.
- A stored text older than `pdf-9`, `jats-8`, `html-2` or `markdown-2`
  re-derives on its next open unless something points into it
  (`open::has_dependents`: a conversation turn, a citation of any tab, or a
  mark of the reader's appraisal).
- **v0.3.0 is released** (2026-12-26, tag on PR #235's merge): all work since
  v0.2.0, with the log file's fix and the draft consent text. How it is built
  and why it is signed ad hoc without the entitlements: DECISIONS, *Releases*.
- **Merged** (design and plan of each in `docs/superpowers/`, its calls in
  `docs/DECISIONS.md`; the PRs in `git log`): phase 2 (2a–2d); phase 3, the
  shared paper library; the PRISMA 2020 tab (v0.2.0, PR #158, the first
  tagged release, an unsigned macOS `.dmg`); the Evidence weight tab with
  its blinded appraisal, reviewers and export (runs are kept as made, never
  re-judged; the RoB 2 guidance PDF in `docs/smokescreens/private/` is CC
  BY-NC-ND and never committed); the Overview's radars, retraction and
  transparency axes; run progress bars; the Transparency tab; the reviews'
  follow-ups (#189 to #206); and the re-pins to bmlib up to #962. Their
  hand checks are owed (`docs/HAND-CHECKS.md`).

## Next

1. **Three bmlib fixes, decided by the maintainer on 2026-12-26**, one PR each,
   Rust and Python with shared fixtures, then a re-pin here. #954 is built;
   #960 and #958's option 2 are not started and wait for bmlib PR #965 (below).
   - **#954 is built**: bmlib **PR #966**, open. A quote may leave out a
     superscript citation mark after punctuation or a word of four letters or
     more. After a digit (`10³`) or a shorter word (`m²`, so also `RCT¹²`) it
     stays refused, and so does a lone `²` or `³` after any word, a closing
     bracket or a short word's full stop. The maintainer has two things to look
     at before it merges (*Owed by the maintainer*). **Once merged**: re-pin,
     run the labelled quotes, and update *State* (its *Open* note on #954) and
     ROADMAP's #954 entry.
   - **#960** (option 2): a RoB 2 domain 5 second look that says `found: false`
     beside a quote that is in the paper contradicts itself, so it is refused
     and asked for again; if it still does, the measurement is undecided and
     its error names the quotes.
   - **#958** (option 2): when the retry fails too, the final error names every
     refusal's reason, not only the last. No new stored field; a discarded
     reply's lost quotes are not kept (option 3, not chosen).

   **#963** (a stop given to the chat but not to the agent) is merged as bmlib
   PR #964, not in our pin; we give it to the agent, so it does not reach us.
   Another session has bmlib **PR #965** open (more of #958's Rust log lines,
   its option 1); it edits files that #958's option 2 changes too
   (`full_text_agent.rs`, `pico_agent.rs`), so start #958 and #960 once it is
   merged. After these: the maintainer's pick from ROADMAP (*Later*, or the
   Evidence weight tab's step 5).
   **#189** keeps one item: a 3xx from the export URL, unconfirmed (the
   retraction hand check's first download would show it). **#195** keeps what
   needs a call or has no use yet: an unreadable earlier run opened from the
   history shows the error banner, not the tab's held-apart note; `check_shape`
   goes by today's statements (due when a prompt version adds one); a second
   `open` resolving before the first's automatic run (nothing reaches it today).
   That a newer build's run reads *earlier prompt* stays (the maintainer's call,
   2026-12-11).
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

- **Delete old `StudyAnalyzer.log` files once** (written before PR #233, they
  may hold an API key; the one on the development Mac held no request on
  2026-12-26). v0.2.0 writes the key too; v0.3.0 carries the fix.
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
- **Say if a charge should not count as digits** (`Ca²⁺`, `SO₄²⁻`): bmlib PR
  #955 is merged with it, in our pin; your call named exponents, subscripts
  and citation marks.
- **Look at two things on bmlib PR #966** (#954) before it merges:
  - confirm its cost: a quote that leaves out a lone `²` or `³` after a word
    (`mortality²`) or a short word's full stop (`et al.²`) stays refused, since
    `height²` and `lbs/in.²` look the same;
  - its body says the change can never refuse a quote accepted before. It can,
    in a contrived case (run with its Python matcher on 2026-12-27): the paper
    has the sentence twice, once just past a *No* and ending at a mark
    (`No serious … mortality¹²`), once without the *No* and a comma apart. The
    quote of the second is cited today and refused there as a negation. Its
    measurement (sentences of 4,420 articles) met no such quote.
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
