# HANDOVER

_Last updated: 2027-01-02 (this session: iOS step 2, bmlib's rule for the
library's folder, built as bmlib PR #1010; the pin moved to bmlib 0.16.0;
step 1 is merged, not yet run on a phone). Earlier sessions are in git
history._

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
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `a6a12267`, bmlib
  `main` after PR #1007: bmlib 0.16.0, crate 0.7.0. It does not hold bmlib PR
  #1010 (the library's folder on a phone). No code here changed with it.
  **New since the last pin** (`7212a9cb`):
  - bmlib #999, #730: OpenAI's GPT-5 and GPT-6 models can be talked to.
    OpenAI ends `gpt-4o`, `gpt-4o-mini`, `gpt-4.1` and `gpt-4.1-mini` on
    2027-01-14. Settings lists the provider's own models, and proposes
    bmlib's default when a provider is chosen: now `gpt-6-luna` for OpenAI
    (it was `gpt-4o-mini`) and `deepseek-flash` for DeepSeek (bmlib #995; it
    was `deepseek-chat`). Both think before they answer, which is slower and
    dearer and counts against the reply's room (`MAX_REPLY_TOKENS`). We send
    no `think=`. **A stored choice is not changed**: a reader who keeps one
    of the four ended models gets the provider's refusal after that day, and
    picks another in Settings (the builder's call, for the maintainer to
    confirm). **Not seen**: a call to `gpt-6-luna` from the app (bmlib's
    HANDOVER says the OpenAI account had no credits on 2027-01-02);
  - bmlib #996, #733: a call whose price bmlib does not know has no cost,
    where it had a guess. We show and store no cost, so nothing changes, and
    we do not call `refresh_prices`;
  - bmlib #731: `honours_temperature` is false for DeepSeek's models but
    `deepseek-chat`, so `chat_json` asks again after a truncated reply of
    theirs, where at temperature 0 it otherwise would not.

  From the pin before that (`7212a9cb`, bmlib `main` after PR #998; it was
  new against `ccac2838`):
  - bmlib #990 (PR #994): the embedder packs at most 512 tokens into a batch,
    so 16 table-like chunks take 0.8 GB on a Mac instead of 8.1, in half the
    time (bmlib's numbers). Stored vectors stay valid;
  - #74 (bmlib PR #998): `KeyringVault` keeps API keys on iOS;
  - bmlib #972 (PRs #978, #989): a quote whose exact occurrences are all passed
    over (just past a negation, or a lost exponent) is now found near-verbatim
    elsewhere when there are five or more of them; five used to hide every
    other place. From 64 on it is still refused (bmlib #529). A quote can also
    now be refused, where the place found contradicts it. A quote cited before
    keeps its stored citation. The 126 labelled quotes are judged as before.

  From the pin before that (`ccac2838`):
  - bmlib #984 (PR #987): an appraisal file whose reviewer's name is longer
    than 80 code points (our own limit, so no file of ours) is refused at
    import, and a refusal shows at most 80 characters of a field name from the
    file, a cut one ending in `…`, with control characters escaped;
  - bmlib #958, its log lines (PR #986): the condensation harness logs a
    failed batch and a dropped item, which our log file now holds. #958 stays
    open.

  From the one before (0.15.1, `48853101`): `quality::agreement` and
  `risk_answer` (bmlib PR #981), and the Overview matches outcomes by bmlib's
  `outcome_key`, which keeps a combining mark in its word where ours split at
  some.

  From the pin before that one (0.15.0, `50355658`):
  - bmlib #911: PRISMA's judgement type is `PrismaJudgement` and the
    transparency agent's `StatementJudgement`, renamed here; RoB 2's
    `Judgement` keeps its name. The stored and served words are the same;
  - bmlib #968: a quote whose every exact occurrence is passed over as a
    negation is looked for near-verbatim elsewhere, so the one contrived
    quote refused since #966 is cited again (bmlib's fixture holds it, ours
    does not). bmlib #971: a near-verbatim quote is tested past an opening
    article its window left out, so one may now be refused as a negation. A
    quote cited before keeps its stored citation. The 126 labelled quotes are
    judged as before, with the same margins;
  - bmlib #865: a library record that held a bidi control in a title, author
    or origin is a scan problem (`BidiControl`). The record is still used, so
    the manual clear lists it as odd and its users stay known. The clear's
    note therefore says *odd things*, no longer *things it did not use*, and
    a paper whose recorded title is blank is listed by its folder's name.
    **Not seen on screen.** A record whose installation label holds U+061C,
    U+2028 or U+2029 is no longer read (the clear then says *other users
    unknown*); our own label falls back to the app's name.

  From the earlier pins (DECISIONS, *Quotes* and *Evidence weight*; #958's log
  lines and #963 changed nothing here):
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
    `passage_match.json` holds the cases;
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
- **The agreement view** (design
  `docs/superpowers/specs/2026-12-28-agreement-view-design.md`, approved
  2026-12-29) is built whole: the measure (bmlib PR #981), the import (PR
  #247) and the screen (Papers → *Agreement*, plan
  `2026-12-30-agreement-3-screen.md`), with migration 24 for its marks. It is
  agreement between humans, machines, and humans and machines, to find
  systematic problems in either. Other reviewers come in only by their
  exported appraisal file; opening the screen marks the imported papers for
  the reviewer, whose later appraisal of one is not blind. Its calls:
  DECISIONS, *Agreement view*. **Seen only in a browser with a mocked
  backend** (`docs/HAND-CHECKS.md`). The list of papers behind a count (the
  design's step 4) is left until wanted.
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
  follow-ups (#189 to #206); and the re-pins to bmlib up to 0.15.1. Their
  hand checks are owed (`docs/HAND-CHECKS.md`).

## Next

1. **Phase 4 (iPhone/iPad), step 1, on the phone.** The step is merged (**PR
   #254**, with the design's PR #253; what its reviews left is #255). The
   plan is
   `docs/superpowers/plans/2027-01-01-ios-1-app-on-iphone.md` (Tasks 1 to 8),
   the calls are in DECISIONS, *Phase 4*: an iOS project, the screen on a
   phone, Q8_0 and hosted models only, the screen kept on and the model
   unloaded on a memory warning, mobile data, interrupted work named, and the
   copies iOS makes deleted. CI lints the Rust for iOS. It runs in the iOS
   simulator. **Nothing of it has run on a phone**: Task 9 is owed, with the
   maintainer (`docs/HAND-CHECKS.md`, its first entry), including the two
   measurements the design wants from this step (memory with the search model
   and the *Original* tab; the hand-off's peak, #70). A signed release build
   is made by `scripts/ios.sh phone` (README) with Xcode's wildcard profile,
   so the developer account is not touched; `tauri ios build` itself has not
   been run on a device build.

   **Step 2, bmlib's rule for the library's folder, is built**: bmlib **PR
   #1010** (open; bmlib #1009; plan
   `2027-01-02-ios-2-bmlib-library-folder.md`). `Library::open_in` takes the
   folder the user picked: it is the library if it holds the marker, else its
   `Paper library` is, else that folder is made; `Chosen::made` says which.
   `Library::find_in` does the same without ever making one, for the bookmark
   resumed at launch. Both are in `bmlib-ffi` for MedicalFactChecker. A folder
   seen to lie inside a library is refused: one above it holds the marker, or
   a library's record shows it to be a `papers/`, a paper's folder, the
   Retraction Watch folder or a `records/`. To see that, bmlib reads only
   `.json` files of at most 1 MiB, in the picked folder and in folders named
   `records`, since *On My iPhone* holds every app's files. **Not seen on a
   phone**: iOS is expected to hide the folders above a picked one, so there a
   folder inside another app's library with no record in it (an *empty*
   `papers/`) is not refused (`docs/HAND-CHECKS.md`, first entry).

   **Then**, by the design (`docs/superpowers/specs/2027-01-01-ios-design.md`,
   §9): step 3, StudyAnalyzer's library on iOS (§4: the folder picker and the
   bookmark, `open_in` after a pick and `find_in` at launch and on coming to
   the front, the two messages, the two refusals); then MedicalFactChecker's,
   and *Open in StudyAnalyzer* on iOS. Step 3 starts with a re-pin to a
   bmlib `main` that holds PR #1010.
   That two apps can share a folder was tried on the maintainer's iPhone
   (`spikes/library-phone/FINDINGS.md`). **Still owed by that test, before step
   3**: open both test apps after the next restart of the phone; then delete
   *Library A* and open *Library B*. After that `phone.sh remove` and delete
   the folder *Paper library test* in Files.

   **A release before 2027-01-14.** The pin is at bmlib 0.16.0 (*State*),
   but v0.3.0 (2026-12-26) has the old one, which can talk to none of the
   models OpenAI keeps after that day. A reader of the released app who chose
   OpenAI has no working model from then on, until a release with this pin.
   It would also be the first with the agreement view and iOS step 1's
   desktop changes (the *Original* tab draws only the pages near the view).

   Known and not done in step 1: the model's download starts over after a
   break (bmlib #1006), and one ended with the app leaves its partial file
   behind (bmlib #1008); nothing starts the Retraction Watch refresh by itself
   when the phone leaves mobile data (the next Overview opened does);
   Settings' hint about pulling a model for a local provider still shows on a
   phone; the 1024-pixel icon has an alpha channel (a store matter; the store
   itself waits on #20). What the two reviews of #254 left is **#255**; its
   one item that may bite on a phone is leaving the app while a paper is being
   indexed (read in the code only, so it is a hand check first).

   Still open beside it: the agreement view's hand check and a release, since
   v0.3.0 (2026-12-26) has none of it.
2. **Open follow-ups.** **#189** keeps one item: a 3xx from the export URL,
   unconfirmed (the retraction hand check's first download would show it).
   **#195** keeps what has no use yet: `check_shape` goes by today's
   statements (due when a prompt version adds one); a second `open` resolving
   before the first's automatic run (nothing reaches it today). Its unreadable
   earlier run is a note (the error kind `unreadable`) in the Transparency tab
   and, with **#241**, in the Evidence tab, where it sits above the tab's
   sides so a blind reviewer sent there by the Overview sees it (the builder's
   call; DECISIONS, *Transparency* and *Evidence weight*). **Not seen on
   screen** (`docs/HAND-CHECKS.md`). PICO and PRISMA have no such note: a
   damaged run of theirs fails the view (no issue; none was asked for). That a
   newer build's run reads *earlier prompt* stays (the maintainer's call,
   2026-12-11).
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
   bumping `CONSENT_VERSION`, before the first real export. The files are
   now read by StudyAnalyzer's own agreement view; the separate
   senior reviewer app is no longer planned.
6. **What a page cut short should be** (**bmlib #605**, the maintainer's
   call; today a notice).
7. **#31**: of its two Dependabot alerts only `glib` is left (waits on
   Tauri 3); GitHub withdrew the one on `deepmerge`. The newer `vite` and
   `cookie` alerts were fixed in PR #214.
8. **Open issues.** bmlib's are in ROADMAP (*Phase 1*); the nearest is
   **#577** (point 3). #686 is in the pin (check the Windows key item's
   naming on Windows). Ours: **#224** (a Chinese or Japanese quote in `“…”`
   is never looked up; needs the maintainer's floor), **#70** (memory at the
   cap, phase 4). A Svelte component documents itself in a `/** … */` at the top
   of its script (#14).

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
- **Check the risk-direction table** (bmlib PR #981, `risk_answer`): *No*
  points to risk for 1.1, 1.2, 2.5, 2.6, 3.1, 3.2 and 5.1, *Yes* for the
  other 15, read from the colours of the RoB 2 guidance (pages 17, 28, 29,
  45, 54, 63 and 64).
- **Approve the design**, or note what changes.
- **Say if a charge should not count as digits** (`Ca²⁺`, `SO₄²⁻`): bmlib PR
  #955 is merged with it, in our pin; your call named exponents, subscripts
  and citation marks.
- **Say whether the app may be installed on the iPhone** with Xcode's
  wildcard profile (no change to the developer account), and be there for the
  phone checks (`docs/HAND-CHECKS.md`, first entry). Later, before TestFlight:
  whether the app gets an identifier of its own in the developer account.
- **Confirm the re-pin's call** (*State*, the bmlib pin): the app does not
  change a stored choice of a model OpenAI ends on 2027-01-14; the provider
  refuses it and the reader picks another. And say when to release.
- **Confirm the calls of iOS step 1** (DECISIONS, *Phase 4*): *Not now*
  declines the download; on mobile data the Retraction Watch line says it
  waits for another network even when an earlier download had failed; the
  screen-on change is not logged.
- **Confirm bmlib PR #998's two calls**: on iOS a key is readable only while
  the phone is unlocked (an encrypted backup carries it to a new phone), and is
  not synced to iCloud.
- **Confirm bmlib's calls in PRs #970, #973 and #978** (bmlib's HANDOVER lists
  them: a lost exponent follows #968's rule; #971's rule is confined to a
  window that left the quote's article out; below a threshold of about
  0.85 a place beside one passed over can be lost, and ours is 0.98).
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
