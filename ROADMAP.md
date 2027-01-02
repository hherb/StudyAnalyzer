# ROADMAP

Planned work, decided unless an item says otherwise, and not started. Where to
start on an item is in `HANDOVER.md`; remove an item here once it has landed.
The argument for every item is in the design,
`docs/superpowers/specs/2026-10-21-studyanalyzer-design.md` (§ numbers below).

---

## Phase 1: bmlib additions (spec §7) — done

Every item merged in bmlib by 2026-10-31 (last: PR #586), all in bmlib 0.12.0
(published). What each gives phase 2: chunk storage and search
(`bmlib::embed::store`; F16 ↔ Q8_0 makes every paper stale), `lookup_record`,
the PICO agent, context windows
(the maximum or `None`, never a guess), streamed chat (only `openai`,
`deepseek` and `ollama` report usage), canonical text (code-point spans; a
PDF's text as extracted, so a table quote may fail to locate, §5.2),
`FullTextResult.jats_xml`, `find_passage` (fixture `passage_match.json`) and
the embedder with our GGUF (`hherb/snowflake-arctic-embed-l-v2.0-gguf`,
pinned by revision, size and sha256).

Open bmlib issues on landed items that phase 2 may meet: **#529**
(`find_passage`),
**#560** (`assess_full_text` strictness), **#561** (Rust's `chat()` retries
nothing) and **#958** (a refused reply that is asked for again: since bmlib PR
#967, in our pin, the error names every refusal when all replies are refused;
one followed by a failed request still leaves only a log line, and its quotes
are not kept); all four are maintainer decisions. In our pin since
the re-pin to bmlib 0.15.0 (now 0.16.0): bmlib PR #969 (#911: PRISMA's `Judgement` is
`PrismaJudgement`, the transparency agent's `StatementJudgement`), PR #970
(#968: a quote whose every exact occurrence is passed over as a negation is
looked for near-verbatim elsewhere), PR #973 (#971: a near-verbatim quote is
tested past an opening article) and PR #974 (#865: a record that held a bidi
control, a blank title). #960 (RoB 2 domain 5's second look: a quote
that is in the paper beside `found: false` was not counted, so the measurement
read missing) closed by bmlib PR #967, in our pin. #954 (a
quote that left out a superscript citation mark was refused) closed by bmlib PR
#966, in our pin. #957 (a superscript citation mark directly after
a phrase hid it from the extractors and the domain 5 checks) closed by bmlib PR
#961, in our pin; #956 (RoB 2 domain 5's
second look dropped a refused quote and its reason) closed by bmlib PR #959, in our pin; #952 (an
exponent in `<sup>` was run into its number) closed by bmlib PR #955, in our pin (`jats-8`, `html-2`);
#528 (a quote that lost the paper's exponent was cited) closed by bmlib PR #953,
in our pin; #950
(a quote that starts just past *No* was cited, the claim reversed) closed by
bmlib PR #951, in our pin; #946 (a near-verbatim quote in a script without
spaces was refused) and #949 (an article for *No* at a quote's start was cited)
closed by bmlib PR #948, in our pin; #651 (the quote guard missed an arm swap
and a spelled-out number) closed by bmlib PR #947, in our pin; #647 (PICO
dropped a refused quote's reason) and #656 (the 2 M code-point HTML cap) closed
by bmlib PRs #727 and #740, in our pin;
**#566**, **#567** (context window); #572 (closed by bmlib PR #715, in our
pin); #577 (points 1–2) and #618 (both closed by bmlib PR #696, in
our pin; #577 point 3 stays open) and #617 (closed by bmlib PR #692, Python only), all on PR #615's code,
in our pin since bmlib #622, which also fixes #573 and #578 (PICO agent, `chat_json`); **#581**, **#582**, **#585** (record lookup; #583 closed by bmlib PR #679), **#605** (what a
page MuPDF cuts short should be; a notice today; #619, MuPDF's messages on a
failed read, closed by bmlib PR #670, in our pin); **#628** (headings missed once the body size is measured
right) and **#623** (what `pdf-4`'s review left); and minor
canonical-text issues **#552**, **#553**, **#557**,
**#558**. Opened by phase 2b: #634 (the API-key store) moved there in bmlib PR #687 (in our pin), which opened #686 (Windows names the item differently in each language; closed, in our pin); PR #92's review opened #688 (`eprintln!` warnings lost in a packaged app; closed by bmlib PR #693, in our pin, which filed **#694**, the FFI half) and #689 (damaged vs locked, closed by bmlib PR #690, in our pin); #635, #632,
#633, #563 and #654 closed by bmlib PRs #650, #648, #643, #653 and #655, all in our pin. Since: #636 (section names the PDF segmenter
missed), #548 and #549 (Markdown fences and quadratic emphasis) closed by
bmlib PRs #672 and #675, #624 (record full-text sources untyped in Rust)
and #564 (Rust `normalise_pmc_id` took Unicode digits) by #677 and #678, all
in our pin. Phase 2c met #665 (a defect in one batch of a partial
condensation is only a note; a decision, Python only; closed, in our pin); #638,
#640–#642, #646, #658/#576, #659, #662, #616, #664 and #667 closed by bmlib PRs
#639, #644, #657, #660, #661, #663, #666, #668 and #669, in our pin; #609
(no progress while a long paper is condensed) and #673 (a split item's
progress) by bmlib PRs #674 and #676, in our pin. #680 (no Rust model listing) by #682, in our pin; #681 (Rust's Gemini
chat URL had an extra `/v1`) closed by bmlib PR #732, in our pin. The 2b click-through's
round 2 led to bmlib PR #700 (a model's output limit beside its window, so a
reply's room can grow with the window; merged, in our pin). PR #100's review opened #702 (a non-streamed chat, every PICO
call, is capped at the 45 s request timeout, so a large `max_tokens` on a
slow thinking model times out instead of stopping at its length); fixed by
bmlib PR #706 (in our pin, with #709, which fixes #705: Anthropic refuses
`temperature`); its finalcheck's fixes are bmlib PR #712 (in our pin).
#705's fix opened #707 (`think=` refused by current Claude models; closed by
bmlib PR #711, in our pin), #708 (`chat_json`'s no-retry rule at
temperature 0 assumed greedy sampling; closed by bmlib PR #729, in our pin) and #707's opened #710 (current Claude models return no
thinking text unless asked for a summary; closed by bmlib PR #713, in our
pin). We send no `think=`. PR #105's review opened #744 (the PDF
sought beside JATS was never retried, and a failed search for it looked like
none; closed by bmlib PR #745, in our pin); PR #108's review opened
#746 (`http-408` read as final, and only the first failure beside JATS
judged; closed by bmlib PR #747, in our pin); PR #105's click-through opened
#748 (every PDF link of a CC BY paper answered a bot screen's 403; PMC's AWS
Open Data bucket serves it; closed by bmlib PR #749, in our pin; its follow-ups #750 and #751, the
bucket's record and JATS, closed by bmlib PR #752, in our pin). #649 and
#652 (a *Stop* left the server reading the prompt) closed by bmlib PR #714, in
our pin. The Transparency tab reads registry IDs by bmlib's rules: #860,
#867, #869 and #872 (an ID named in two spellings) closed by bmlib PRs
#866, #870 and #878, in our pin; #876 (an ID its quote does not print)
closed by bmlib PR #882, in our pin; #871 (an EU CT number without its
last two digits) is below. JATS
text: #868 (a `<break/>` welded the words on either side) and #874 (a word
hyphenated at one would have gained a space) closed by bmlib PR #875, in our
pin (`jats-3`); #877 (paragraphs in one table cell joined with nothing
between them) closed by bmlib PR #880, in our pin (`jats-4`); #879 (many
empty elements in one parent are quadratic, synthetic so far) closed by
bmlib PR #881, in our pin; its like, #883 (many `<target>` or `<sup>`
children in one `<aff>`), closed by bmlib PR #884, in our pin; #873 (the
`<table>`s of one `<table-wrap>`: cells cut, panels mixed) closed by bmlib
PR #886, in our pin (`jats-5`); #885 (`rowspan` was never read) closed by
bmlib PR #916, in our pin (`jats-6`). bmlib's pre-release review of
2026-12-17 opened four that reach our tabs: #906 (a digest that lost a
batch) and #908 (IRCT, jRCT, an ID printed with a space) closed by bmlib
PRs #917 and #918, in our pin; #909 (a re-check that condenses to
nothing), #910 (one bad PRISMA judgement; a quote needs two words) and
#871, decided on 2026-12-18, closed by bmlib PRs #921, #923 and #920, in
our pin; #922 (Python's `assess` and a custom condenser's empty digest),
#909's follow-up, closed by bmlib PR #929, in our pin. #907 (the appraisal
file's reader) closed by bmlib PR #924, in our pin. The two points those
PRs left (a CJK quote refused by the floor; a quote without an EU CT
number's fourth group) closed by bmlib PR #933, in our pin. #926 (a
three-group EU CT number under the EU CT word), #927 (an ID printed with
typographic hyphens) and #935 (`find_passage` read a run of Han as one
word) closed by bmlib PR #938, in our pin. #931 (a Chinese or Japanese PDF
title read as junk) and #932 (the full-text check's headings were English
only) closed by bmlib PR #941, in our pin (`pdf-8`). Its #940 (a Greek,
Cyrillic or Hangul PDF title reads as wordless) closed by bmlib PR #943
(`pdf-9`), and #861 (a marker inside a `<role>` stayed in it) by PR #942
(`jats-7`), both in our pin.

## Phase 2: StudyAnalyzer on macOS (+ Linux, Windows)

Scope (§9): start screen, full-text retrieval with upload/paste fallback,
canonical text, Interrogator, PICO tab, settings, SQLite storage, the hand-off
file and link, style A light and dark, built sandbox-ready. Four plans, each in
`docs/superpowers/plans/`:

| Plan | Scope | Waits on |
|---|---|---|
| **2a** | Scaffold, storage, start screen, file/paste/identifier intake, retrieval, canonical text, full-text check, paper pane, contact email | **landed**, PR #10 |
| **2b** | Interrogator: chunks + embeddings and model download, whole-paper vs retrieval mode, streamed answers, quote marking, `find_passage` threshold by measurement, citations and highlights, provider/model settings, keychain | **landed**, PR #51 |
| **2c** | PICO tab | **landed**, PR #59 (the click-through is owed) |
| **2d** | `.studyanalyzer` hand-off file (container, versioning) and `studyanalyzer://` link, single instance | **landed**, PR #75 (the click-through is owed) |

## Phase 3: the shared paper library, then "Open in StudyAnalyzer"

Design `docs/superpowers/specs/2026-11-13-shared-paper-library-design.md`
(approved 2026-11-13; it replaces the old phase 3, which copied each paper
into each app). A visible library folder the user picks once in each app;
plain files, write-once sources, one record per installation, nothing deleted
automatically. Four steps (design §8), each PR with its own plan: bmlib's
`library` module (1a, merged as PR #754; 1b `FullTextService` on it, merged
as PR #763; 1c bmlib-ffi, merged as PR #764), StudyAnalyzer on it in four PRs
(2a sources by digest, merged as PR #116; 2b the Library setting with the move
and the switch, merged as PR #117; 2b′ the macOS bookmark, merged as PR
#120; 2c the manual clear, merged as PR #123), MedicalFactChecker (macOS) on
it (in bmlibrarian_lite, four PRs, all merged: 3a the setting and bookmark,
lite PR #787; 3b the fetch, #793; 3c the move, #804; 3d the clear, #805;
lite's desktop and Android follow),
then *Open in StudyAnalyzer* writing a hand-off file. iOS and Android join in
phase 4 (Files folder bookmark; Android's folder picker). Every bmlib-family
app uses the library wherever its platform allows (decided 2026-11-15), so a
paper is downloaded and kept once.

## The Evidence weight tab (risk of bias and paper weight)

Designs `2026-11-09-evidence-weight-design.md` (the method, RoB 2 with D5
from facts, the ladder) and `2026-11-24-evidence-weight-tab-design.md`
(approved 2026-11-25: the machine verdict first). Phase 1 (bmlib's pieces)
has landed. Phase 2 (the machine verdict, the tab) is merged as PR #164,
its follow-ups (#165, #166) as PR #167; bmlib #813 and #818 closed by bmlib
PR #820, in our pin.
Phase 3, the reader's own blinded appraisal, compare and conformance (EW
§5; `2026-11-26-evidence-appraisal-design.md`, plan
`2026-11-26-evidence-tab-3-appraisal.md`), is merged as PR #172, on bmlib
#821's `allowed_answers` (in our pin); its follow-ups #170 and #171 are
fixed. Phase 4, reviewers and the appraisal file (no import into
StudyAnalyzer; a separate senior reviewer app reads the files), is designed
in `2026-12-04-evidence-reviewers-export-design.md`: 4a bmlib's format
(merged, bmlib PR #827), 4b reviewers and per-reviewer blinding (merged,
PR #175), 4c consent and export on the re-pinned bmlib (merged, PR #178;
its follow-ups #176, #177, #179 and #180 in PR #181, #177 point 4 in PR
#182, #183 in PR #184). Marking a sentence by touch (which likely catches
only the first word) needs a device check in the main design's phase 4.

Step 5, **the agreement view**, is designed in
`2026-12-28-agreement-view-design.md` (approved 2026-12-29): how far humans
agree with humans, machines with machines and machines with humans, per
signalling question, domain and overall verdict, with the direction of each
difference. Other reviewers come in only by their exported file, so
StudyAnalyzer imports appraisal files after all and the separate senior
reviewer app is dropped. Four steps, each its own PR and plan: bmlib's
`quality::agreement` (merged, bmlib PR #981, in our pin); the import (merged,
PR #247); the screen, which marks the imported papers as seen for its reader
(built, plan `2026-12-30-agreement-3-screen.md`); and, later if wanted, the
list of papers behind a count, which the mark already covers.

Then later: ROBINS-I and other tools, registry checks, and a study-type
classifier trained on the collected labels.

## Phase 4: iPhone/iPad, then Android

The **measurement spike** is done (`spikes/embedder-phone/FINDINGS.md`): the
search model is fast enough on an iPhone 13 Pro Max, and phones get **Q8_0**
(DECISIONS, *Phase 4*). The model is already loaded only when retrieval mode
needs it, and then stays loaded until the app quits, or on iOS until a memory
warning unloads it. What had to come first, bmlib **#990** (the embedder's
batches took 1 MB per token) and **#74** (the iOS keychain), is in our pin.
**iOS** is designed in `docs/superpowers/specs/2027-01-01-ios-design.md`
(approved), in five steps: the app on the iPhone (merged, PR #254; its phone
checks owed: HANDOVER, *Next*), bmlib's rule for the library's folder (built,
bmlib PR #1010, not yet in our pin, which is bmlib 0.16.0), StudyAnalyzer's
library on iOS, MedicalFactChecker's, and *Open in StudyAnalyzer* on iOS.
Later on iOS: a library in iCloud Drive, a server address for Ollama, the
other tabs by touch, export and import, a download that continues after a
break (bmlib #1006), and the Retraction Watch refresh starting by itself when
the phone leaves mobile data. **Android** gets its own test and design. Not
measured yet: the app and the fixed embedder on a phone, an iPhone or iPad
with less memory, and Android.

## Later, outside the design

Per-model parameters (§6.6; was #49, closed 2026-11-17): every call sends
temperature 0 (none to Anthropic) and `max_tokens` from the window; add a
knob only when use shows one is needed.

Indexes on the analysis tables (`prisma_citations(prisma_item_id)`,
`prisma_runs(paper_id, canonical_id)`, PICO's likewise; from #153): a
migration once profiling shows a slow tab.

The Overview tab (`2026-12-07-overview-radar-design.md`, §7): step 1 (the
radars for the Evidence weight and PRISMA runs, the overlay, matching and the
blinding setting) is merged (PR #185; its follow-ups #186 and #187 in PR
#188) and step 2 (retraction status) is merged (PR #190); step 3, transparency
(`2026-12-09-transparency-design.md`), is built: the bmlib agent (PR #863),
the tab (PR #194) and the disclosure-completeness axis (PR #196). Later, if
wanted: bmlib's `TransparencyAnalyzer` database lookups as one more shape
(a non-goal of the transparency design).

Further analysis tabs (the Transparency tab and its Overview axis are
built), each its own tab on the PICO pattern (the PRISMA 2020 tab is built and its shared
run-tab lifecycle is the one to reuse); "study assessment" is covered by the
Evidence weight tab (a non-goal of the Overview's design); fetching a
review's supplements (and open registry records), so *reported elsewhere,
not checked* can be checked (PRISMA design §11); PRISMA extensions (ScR,
NMA), later; store submission (blocked on #20, MuPDF's licence); fine-tuning
the embedder; other senders (bmlibrarian_lite's desktop app).
