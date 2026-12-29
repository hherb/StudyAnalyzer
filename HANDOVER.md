# HANDOVER

_Last updated: 2026-12-29 (this session: the agreement view is designed and
approved, no code; before it #241 and #195, an unreadable earlier run is a
note in the Evidence and Transparency tabs, and v0.3.0 released). Earlier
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
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `2e032dba`, bmlib
  `main` at PR #967's merge. **New since the last pin** (`dd475e72`), with no
  code change here (DECISIONS, *Evidence weight*):
  - bmlib #960: a RoB 2 domain 5 second look that says `found: false` beside a
    quote that is in the paper contradicts itself, so it is refused and asked
    for again. Refused twice, the measurement is undecided where it read
    missing (5.2 PY, D5 High), and the tab's note on D5 and beside the number,
    the one any failed second look has, names the passage found, in the paper's
    wording, and each quote lost. **The cost**: one more request, and a model
    that always fills `quotes` leaves the measurement undecided. **Not
    measured**: how often a real model does. A run made before this pin keeps
    what it stored;
  - bmlib #958, its second option: when every reply is refused, the error of
    every tab's run (PICO, PRISMA, Transparency, Evidence weight) names each
    refusal (`2 replies could not be read: reply 1: …; reply 2: …`); one and
    the same reason twice is named once, as before. Nothing here compares a
    whole message. **Not kept** (#958 stays open, a decision): a refused reply
    when the request after it fails (the error is the request's own; the
    refusal is a log line), and a refused reply's lost quotes (its third
    option, not chosen). **Not seen on screen**: how the longer note reads
    (`docs/HAND-CHECKS.md`).

  From the pins before (bmlib #954, #957, #956, #952, #528, #950; DECISIONS,
  *Quotes*; #958's log lines and #963 changed nothing here):
  - a quote may leave out a superscript citation mark (#954; `mortality.¹²`
    quoted without its `¹²`) after punctuation, a closing quote mark or
    bracket, a percent sign, or a word of four letters or more; a quote that
    ends just before one is an exact match. **Still refused**, as a changed
    number: raised digits after a digit (`10³`) or a shorter word (`m²`, so
    also `RCT¹²`), and a lone `²` or `³` after any word, a closing bracket or a
    short word's full stop (`mortality²`, `et al.²`, since `height²` and
    `lbs/in.²` look the same). A mark still costs similarity, so a short quote
    without it can fall under the threshold. **Not in our labelled quotes**:
    the two fixture papers print no superscript mark; bmlib's
    `passage_match.json` holds the cases. **One quote cited before is now
    refused** (**bmlib #968**, contrived): the paper prints the words twice,
    once just past a *No* and ending at a mark, once a comma apart; the quote,
    opening with a capital, is refused as a negation;
  - a citation mark in raised digits hides no phrase from the RoB 2 domain 5
    checks (#957), so a quote that dates a plan (`fixed in 2019¹²`) counts as
    one, and D5 may read milder on a text from JATS or HTML. A run made before
    that pin keeps what it stored. **Not measured** on real papers. A refused
    reply and a failed RoB 2 call are logged at WARNING (#958's first option);
  - a quote that the Evidence weight tab's second look (RoB 2 domain 5) lost is
    kept with its reason, in the measurement's one block of lost quotes; a
    second look that says *found* with none of its quotes in the paper fails,
    and its error names each. **Listed twice**: a quote both looks lost. **Not
    seen on screen** (`docs/HAND-CHECKS.md`);
  - a `<sup>` or `<sub>` of digits in JATS or HTML is printed in Unicode's own
    characters (`10³`, `10⁻⁵`, `m²`, `H₂O`, a citation's `mortality.¹²`), for
    the reader and for the model (the maintainer's call of 2026-12-24). So the
    exponent guard below works on a text read from JATS or HTML too. The
    converters are `jats-8` and `html-2`: a stored text read from JATS or HTML
    re-derives on its next open, unless something points into it (below); that
    one keeps `103`, and a quote of `10³` from it is still cited. **Not
    converted**: a list (`1,2`), letters and decimals (`PM2.5`), MathML's
    `<msup>` (bmlib #174), and a PDF's raised digits, which reach the text as
    plain ones. **Not seen on screen**: how the paper pane draws the raised and
    lowered digits (a hand check, `docs/HAND-CHECKS.md`);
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
- **Not in the pin yet, all merged** (bmlib `main` is `50355658`, the
  release of 0.15.0 and crate 0.6.0; the re-pin is due, *Next* 1). What each
  owes us is in bmlib's HANDOVER (*Owed downstream*); none was read against
  our code this session:
  - **bmlib PR #969** (#911, #865 point 1). PRISMA's `Judgement` is
    `PrismaJudgement`, so the re-pin renames it in eleven `use` lines
    (`grep -rn 'prisma2020_models::.*Judgement' crates src-tauri`); the
    transparency agent's is now its own `StatementJudgement`, renamed here
    too; RoB 2's `bmlib::quality::Judgement` keeps its name. A library label
    holding U+061C, U+2028 or U+2029 is refused: no change here, since
    `library.rs` already falls back to `LIBRARY_LABEL_FALLBACK` with a log
    line when bmlib refuses a label. **The cost** there is bmlib's: a record
    whose label holds one of the three is no longer read;
  - **bmlib PR #970** (#968, closed): the search goes on to the fuzzy match
    when every exact occurrence is passed over as a negation. At the re-pin,
    re-run the 126 labelled quotes: the one contrived quote refused since
    #966 should be cited again. A lost exponent (#528) follows the same
    rule (bmlib's call, for the maintainer to confirm there);
  - **bmlib PR #973** (#971): a near-verbatim quote is tested past an
    opening article its window left out, so a near match may now be refused
    as a negation;
  - **bmlib PR #974** (#865): a library record that held a bidi control is
    a scan problem, and a blank title is a gap. Check what `library.rs`
    shows for either.
- **The agreement view is designed** and approved (2026-12-29;
  `docs/superpowers/specs/2026-12-28-agreement-view-design.md`), not
  started: agreement between humans, machines, and humans and machines, to
  find systematic problems in either. Other reviewers come in only by their
  exported appraisal file; no senior role; opening the screen marks the
  imported papers for the reviewer, whose later appraisal of one is not
  blind. It amends the reviewers design (§2, §4.3: import and an agreement
  view are now in StudyAnalyzer) and needs no senior reviewer app.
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
  follow-ups (#189 to #206); and the re-pins to bmlib up to #967. Their
  hand checks are owed (`docs/HAND-CHECKS.md`).

## Next

1. **Re-pin** to bmlib `50355658` (*State*, *Not in the pin yet*: the
   renamed imports, then the labelled quotes, then what #973 and #974
   change here).
2. **The agreement view, step 1** (the design's §11): bmlib's
   `quality::agreement`, Rust and Python with a shared fixture, with the
   outcome key moved from our `overview.rs` and a new table of which
   answer to each signalling question points to risk (the maintainer
   checks that table by hand). It starts with a plan, in bmlib, in a
   worktree. Steps 2 and 3 (import, the screen with its mark) follow here
   on the re-pin after it.
3. **Open follow-ups.** **#189** keeps one item: a 3xx from the export
   URL, unconfirmed (the retraction hand check's first download would show
   it). **#195** keeps what has no use yet: `check_shape` goes by today's
   statements (due when a prompt version adds one); a second `open`
   resolving before the first's automatic run (nothing reaches it today).
   Its unreadable earlier run is a note
   (the error kind `unreadable`) in the Transparency tab and, with **#241**,
   in the Evidence tab, where it sits above the tab's sides so a blind
   reviewer sent there by the Overview sees it (the builder's call;
   DECISIONS, *Transparency* and *Evidence weight*). **Not seen on screen**
   (`docs/HAND-CHECKS.md`). PICO and PRISMA have no such note: a damaged run
   of theirs fails the view (no issue; none was asked for).
   That a newer build's run reads *earlier prompt* stays (the maintainer's call,
   2026-12-11).
4. **The appraisal's hand check** (owed, `docs/HAND-CHECKS.md`). The main
   design's phase 4 (mobile) must also check marking a sentence by touch on
   a phone: it likely catches only the first word (`touchend` at the
   long-press lift).
5. **Phase 3 steps 3 and 4** (MedicalFactChecker on macOS, lite PRs #787,
   #793, #804, #805; *Open in StudyAnalyzer*, lite PR #809) are merged in
   bmlibrarian_lite; their click-throughs are owed in lite's HANDOVER, with
   leftovers lite #796, #797, #799, #803. Lite's desktop (#789) and Android
   (#790) follow. The paper card's *Open in StudyAnalyzer* button is left
   for later (the maintainer's call).
6. **The consent text**: the maintainer edits `config::CONSENT_TEXT`,
   bumping `CONSENT_VERSION`, before the first real export. The files are
   now read by StudyAnalyzer's own agreement view (item 2); the separate
   senior reviewer app is no longer planned.
7. **What a page cut short should be** (**bmlib #605**, the maintainer's
   call; today a notice).
8. **#31**: of its two Dependabot alerts only `glib` is left (waits on
   Tauri 3); GitHub withdrew the one on `deepmerge`. The newer `vite` and
   `cookie` alerts were fixed in PR #214.
9. **Open issues.** bmlib's are in ROADMAP (*Phase 1*); the nearest is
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
- **Confirm bmlib's calls in PRs #970 and #973** (bmlib's HANDOVER lists
  them: a lost exponent follows #968's rule; #971's rule is confined to a
  window that left the quote's article out).
- **Decide what is left of bmlib #958**: a refused reply when the request
  after it fails is only a log line (naming it needs a message an app would
  pin), and Python's `chat_json` retry lines carry the whole reply.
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
