# HANDOVER

_Last updated: 2026-12-19 (this session: PR #216 is merged; bmlib PR #933
is still open, so there was nothing to re-pin). Earlier sessions are in git
history._

Working notes: what is in flight, what is next and what the maintainer
owes. The calls later work builds on are in `docs/DECISIONS.md` (read it
before changing any of them); planned work not yet started is in
`ROADMAP.md`. Each merged phase's full notes are in git history (this file
before 2026-11-14) and in its plan's *Changed while building* / *As
built*.

---

## State

- On GitHub at `hherb/StudyAnalyzer` (public, AGPL-3.0). The design
  (`docs/superpowers/specs/2026-10-21-studyanalyzer-design.md`) is still
  marked *draft for approval*.
- **Phase 1 is done** (every bmlib item of spec §7 and item 11, last merged
  2026-10-31 as bmlib PR #586, in bmlib 0.12.0 / Rust crate 0.3.0).
- **The bmlib pin** (`rev` in the root `Cargo.toml`) is `2915278a`, bmlib
  PR #924's merge (2026-12-18). Since the last pin (`0e85710e`, PR #215)
  it brings the maintainer's calls of 2026-12-18 on the pre-release
  review's issues:
  - **#909** (bmlib PR #921): a Transparency re-check whose condensed paper
    holds nothing on the statement reads *not reported* (no quote, bmlib's
    `EMPTY_DIGEST_EXPLANATION`), with no request to the model. Before, the
    step failed and *Continue* asked the same again. Our test
    `a_recheck_that_condenses_to_nothing_is_done_and_shown` pins it. bmlib
    #922 (Python's `assess` sends a custom condenser's empty digest) is its
    open follow-up.
  - **#910** (bmlib PR #923): one unreadable PRISMA judgement makes that
    item *missing*, not its whole part, and it is asked again. A quote backs
    a claim only with two words or more (a lone ID such as `NCT01234567`
    excepted), in the PICO, PRISMA, Evidence and Transparency tabs; a short
    quote joins each tab's *not found* list. No test of ours used a
    one-word quote.
  - **#871** (bmlib PR #920): an EU CT number with and without its last two
    digits is one ID (EMA's CTIS handbook §2.7.2). The view applies it to
    stored runs too; a stored reply that already lists both spellings
    keeps two entries until re-run.
  - **#907** (bmlib PR #924): bmlib's reader of our appraisal export
    reads a file in linear time and memory. Nothing changes here.

  What each pin brought: `git log -p Cargo.toml` and this file's history.
- A stored PDF text older than `pdf-7` (bmlib #636) or Markdown text older
  than `markdown-2` re-derives on its next open unless something points
  into it (`open::has_dependents`: a conversation turn, a citation of any
  tab, or a mark of the reader's appraisal).
- **Merged** (design and plan of each in `docs/superpowers/`, its calls in
  `docs/DECISIONS.md`): phase 2, 2a–2d (PRs #10, #51, #59, #62, #75, #77);
  phase 3, the shared paper library (PRs #116 to #146, lite's steps 3 and
  4); the PRISMA 2020 tab (PR #151; v0.2.0, PR #158, the first tagged
  release, an unsigned macOS `.dmg`); the Evidence weight tab, its blinded
  appraisal, reviewers and export (PRs #164, #167, #172, #173, #175, #178,
  #181, #182, #184, bmlib #827; runs are kept as made, never re-judged;
  the RoB 2 guidance PDF in `docs/smokescreens/private/` is CC BY-NC-ND
  and never committed); the Overview's radars (PRs #185, #188, migration
  20) and retraction axis (PR #190, migration 21; lite's reading of the
  shared copy is lite issue #854); run progress bars (PR #191); the
  Transparency tab (PR #194, migration 22; bmlib #863's agent) and its
  Overview axis (PR #196; the Overview's three steps are built); the
  reviews' first follow-ups (PR #199: #197, #198 points 1–2, #189's code
  items), those that needed no call (PR #200: #189, #195) and the wording
  calls (PR #201: #192, #198), and #202's stall rule with the re-pin to
  bmlib #878 (PR #203); #204's clock with the re-pin to bmlib #880 (PR
  #205); #206's estimate (PR #207: a step settling in under a second is
  left out of the average, and *taking longer than expected* never shows
  before 3 minutes); bmlib #876's note in the Transparency tab with the
  re-pin to bmlib #882 (PR #208); #202's points 4 and 5 (a paired run's
  count that cannot be read is said under its bar, in fixed words; *Step
  n* keeps *, 1 failed*), which closed #202, with the tests #195 listed
  and the re-pin to bmlib #884 (PR #210); the re-pin to bmlib #916 (PR
  #213); vite 8.3.8 and cookie 0.18.3 for two Dependabot alerts (PR #214);
  the re-pin to bmlib #918 (PR #215); the re-pin to bmlib #924 with #909's
  test (PR #216).
  Their hand checks are owed (below).
- Nothing is in flight. Tests at main: core 966 passed and 1 ignored,
  src-tauri 133, vitest 424.

## Next

1. **Re-pin once bmlib PR #933 merges** (the maintainer's calls of
   2026-12-18 on the two points the #924 pin left): in Han, kana, Thai, Lao,
   Khmer and Myanmar each character is a word, so #910's floor takes a
   Chinese quote and `assess_full_text` counts a Chinese body; and a quote
   printing an EU CT number's `…-41` holds a named `…-41-00`, so the
   Transparency tab no longer shows *(its quote does not give this ID)* for
   it. No code change expected here; run every gate. On 2026-12-19 the PR
   is open with CI green; its description asks the maintainer to confirm
   one point (a quote that runs an EU CT number into more digits,
   `2023-507370-4100`, no longer holds the four-group ID). bmlib PR #929
   (#922, #925, #928: an empty digest from any condenser) is open too; pin
   the merge that holds both if it is in by then. Still open in bmlib:
   #931 (a CJK PDF title reads as junk), #932 (the heading check is English
   only, so a paper headed in another language never opens), #935 (from
   #933's review: `find_passage` reads a run of Han as one word, so a
   Chinese quote that is a phrase inside a sentence passes the floor and
   is still not located), and two that reach the Transparency tab's IDs:
   #926 (`EU CT number 2023-507370-41`, three groups under the EU CT word,
   is not found) and #927 (an ID printed with typographic hyphens is not
   found).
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
3. **The appraisal's hand check** (owed, below). The main design's phase 4
   (mobile) must also check marking a sentence by touch on a phone: it likely
   catches only the first word (`touchend` at the long-press lift).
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

- **Look over #202 point 4's note** (it needs a paired run whose counts
  cannot be read, which a click-through cannot arrange: the database is
  WAL, so a held lock stops no read; the tests pin the event and the
  words): under the blinded appraisal's bar, and under *The machine's
  assessment* on the Overview, *The run's progress could not be read just
  now, so the count may be behind. The run itself goes on.*, gone with the
  next count. The reason is in the log only (it may quote what the run
  found).
- **Hand check of bmlib #876's note** (`pnpm tauri dev`; a model that names
  a wrong registry ID is hard to arrange, so edit a stored run: in
  `transparency_steps.reply_json` change one digit of a registry ID's `id`
  that has a located quote): the Transparency tab shows the ID with *(its
  quote does not give this ID)*, its `[n]` button still highlights the
  sentence, and the paper's real ID is listed under *In the text, but not
  among the IDs taken from the model*.
- **Hand check of #192, #202, #204 and #206** (`pnpm tauri dev`): make one
  Evidence domain fail mid-run (a model that answers it unreadably, or the network cut
  for that step only): [ ] the bar reads *n of m steps, 1 failed* and
  its fill counts the failed step; [ ] a step held in retries reads *taking
  longer than expected* once it has taken 5 times the average step, and the
  next step brings back *about … left*; [ ] a run's first step held for
  10 minutes reads it too (#202); [ ] a blinded appraisal whose first step
  condenses a long paper for more than 10 minutes does not, while its
  batches come in; [ ] (#204) a PRISMA run on a long review whose
  suitability check condenses for minutes estimates the parts left from
  part 1's time alone, not the check's, and a stuck part 2 is flagged after
  5 times part 1; a *Continue* of an Evidence run stopped during an
  outcome's D5 shows no estimate until a real step has settled, and does
  not read *taking longer than expected* before 10 minutes with no event;
  (#206) after an RoB 2 escalation that was not needed the bar keeps its
  estimate (or shows none before a real step has settled), and does not
  drop to *under a minute left* because of it; a healthy step of 2 to 3
  minutes after a few short ones does not read *taking longer than
  expected*.
- **Hand check of #197** (`pnpm tauri dev`, a paper with two models'
  transparency runs): open the Transparency tab, switch to the Overview
  while it still loads, click the Transparency row's cell of the model
  whose run is not the newest: the tab shows the run clicked. (PRISMA
  opens on a run only by an axis of a radar with one run.)

- **Hand check of the transparency axis** (`pnpm tauri dev`, a paper with
  an Evidence or PRISMA run): [ ] every radar has *Transparency* beside
  *Retraction*, and a model with a complete transparency run has a point
  there; [ ] a model without one has a gap (a dashed span, no fill) and
  its cell reads *No transparency run on this version of the text*;
  [ ] the row's cell reads the percentage and the ties (*80 % · Industry
  ties: …* or *No industry ties declared*), and a click opens that run in
  the Transparency tab; [ ] a run with a claim whose quote was not found says so after the percentage
  (*60 % · 2 of its claims could not be checked against the paper · …*);
  [ ] the axis label opens the tab; [ ] a paper with a transparency run
  and no other run lists it (*Transparency, ‹model›: …*) with no radar;
  [ ] a blind reviewer's hidden model stays hidden and its transparency
  run is listed under the radar, or on its own when nothing else is
  drawn; [ ] a run stopped part-way reads *Run not complete*, and one
  with a failed step *Run not complete: a step failed*; [ ] never seen
  yet: the label's place with nine or ten axes.

- **Hand check of the Transparency tab** (`pnpm tauri dev`): [ ] first open
  runs once, five chips with `[n]` buttons highlighting the paper; [ ] a
  long paper condenses, then re-checks each *not reported*; [ ] facts under
  their statements, the ties line, an ID the model missed; [ ] Stop on a
  long paper after its first step: the statements left read *Not final*,
  the ties line *Not complete*, then *Continue* finishes them; [ ] the
  Overview shows the bar.

- **Hand check of the run progress bars**, with `pnpm tauri dev`:
  - [ ] an Evidence run: *Step 1*, *Step 2* with a moving bar, then *n of
    m steps* filling; *about … left* once the third step begins;
  - [ ] a PRISMA run: *Part k of n* and the bar; a PICO run: a moving bar,
    the start and elapsed time, no estimate;
  - [ ] the Overview while a run goes shows its bar, and the radar reloads
    when it ends; two runs at once show two bars;
  - [ ] a blind appraisal's paired run: counts and times only, in its pane
    and on the Overview.

- **Hand check of the retraction axis**, with `pnpm tauri dev`:
  - [ ] a first launch with a contact email downloads the export (~65 MB);
    the Overview reads *Waiting…* until it is built, then a verdict;
  - [ ] with lite's copy already in the library, it is used, not
    downloaded again;
  - [ ] Wi-Fi off: the window's status line names the failure, the axis
    reads *Crossref could not be reached*, and nothing loops;
  - [ ] a retracted paper (DOI `10.1016/S0140-6736(20)31180-6`) reads
    *Retracted* with its notice;
  - [ ] no contact email: the axis says to set one; setting it starts the
    download at the next Overview, also when a stale copy is in use (the
    status line said it is out of date);
  - [ ] PubMed unreachable on a paper's first check: the error banner names
    the label lookup, and the axis reads *unchecked* with *PubMed's label
    not looked up yet*, never *Clear*;
  - [ ] a paper without a DOI: *unchecked*, the reason named;
  - [ ] a damaged stored failure (quit; `sqlite3 … "insert or replace
    into settings (key, value) values ('retraction_watch_failed', '{')"`;
    relaunch with a contact email and a copy older than 35 days, or
    none): the status line says the record of the last failed download
    could not be read and was removed, and the download goes ahead.

- **Hand check of the Overview tab** (nobody has seen a radar on screen),
  with `pnpm tauri dev`:
  - [ ] a paper with two models' Evidence runs and a saved appraisal shows
    two shapes and the bold outline;
  - [ ] blinding on, never shown: the models are listed as hidden; *Show the
    machine's verdicts* draws them. Evidence choice → Overview *Show the
    machine's verdicts* → back to Evidence: it opens on the runs;
  - [ ] the Overview says *Appraising: ‹name›*, with *Switch*;
  - [ ] an open blind appraisal: *withheld*, and it stays blind;
  - [ ] blinding off in Settings: Evidence opens on the runs, no choice;
  - [ ] a run with other outcomes: the note; a review with a PRISMA run: the
    section radar; an axis click opens that run in its tab;
  - [ ] a run stopped before its outcomes: the radar is titled *Evidence
    weight: no outcome assessed yet* and the note names the model;
  - [ ] an off-scale stored value (set `ladder_level` to `certain` in
    `evidence_outcome_results`): no point on that axis, no fill, and the
    table reads *Unreadable: certain*;
  - [ ] never seen yet: axis label placement, the 6 shared rings on trial
    radars (3 categories on some axes, 4 on certainty), phone width, dark
    mode.

- **Edit the consent text** (`config::CONSENT_TEXT`, the design §5 draft)
  before the first real export, and bump `CONSENT_VERSION` with it (any
  change to the text does).
- **Hand check of the export** (no agent has a window or a save dialog),
  with `pnpm tauri dev`, on a database that holds a saved appraisal and a
  shown run:
  - [ ] Settings → *Reviewers* shows *Export of appraisals* for the
    reviewer appraising now; with two reviewers and none chosen this
    launch it says to choose first;
  - [ ] *Export my appraisals* first shows the consent text, the name tick
    (off) and *I agree* / *Not now*; *Not now* exports nothing;
  - [ ] *I agree* opens the save dialog with
    `studyanalyzer-appraisals-‹date›T‹time›Z.json` suggested; the file
    holds the appraisal, its paired run and the shown run, no `name`, and
    no paper text beyond the quotes (bmlib's Python `read_appraisal_file`, on
    bmlib main, reads it);
  - [ ] again at once: *Nothing new since your last export (‹date›)*, no
    dialog; change an answer or note, export: that appraisal alone;
    *Export all*: everything;
  - [ ] *Cancel* in the dialog: *Export cancelled: nothing was written.*,
    and the next export still holds the records; a read-only folder: the
    error says nothing was recorded;
  - [ ] tick *My display name may be included*: *Export all* (or the next
    export with a changed record) has `name`; *Withdraw consent*: the
    next export asks again;
  - [ ] a blind appraisal confirmed but not saved: its file holds the
    appraisal and no paired run;
  - [ ] in a sandboxed build the file is written where the dialog said;
  - [ ] as a second reviewer: their file holds nothing of the first's.
- **Hand check of #183** (`pnpm tauri dev`): confirm steps 1–2 of an
  appraisal and at once click *Settings*: no run goes (no status line,
  *Choose* is not refused as *still assessing*); back in the Evidence tab
  the paired run goes on.
- **Hand check of #177 point 4** (`pnpm tauri dev`, two reviewers): type
  a note in the Evidence tab and at once click *Settings*, then *Choose*
  the other reviewer: no error, and back as the first reviewer the note is
  there. The first click on *Settings* after typing works (it is not
  swallowed). Type a note, click *← Papers* and open the paper again at
  once: the box shows the note.
- **Sign off two calls of 4b against the design's letter** (DECISIONS,
  *Evidence weight reviewers*): *Switch* waits for a run (design §3 lets the
  run go on), and a reviewer lists a paper's unpaired runs once any run of
  that paper was shown to them (design §4.3 says only those shown to them).
- **Hand check of phase 4's follow-ups** (`pnpm tauri dev`, two reviewers,
  a paper with a judged run):
  - [ ] as a reviewer never shown it, the tab opens on the choice; *Show
    the machine's verdict* shows the run (now marked), and *← Current run*
    and *Assess* behave as before; *Appraise it yourself first* is blind;
  - [ ] beside a revealed appraisal, *Machine runs* shows the paired run,
    and a newer run made by the other reviewer is served then (marked);
  - [ ] rename a reviewer who ticked *My display name may be included*:
    Settings says under the reviewers that the rename withdrew the
    consent, the export says *No consent given yet*, and the next export
    asks again; a rename of one who did not tick it keeps their consent;
  - [ ] make *Show the machine's verdict* fail (e.g. lock the database
    with `sqlite3 … "begin exclusive"` held open): the error shows and the
    tab is back at the choice, whose button tries again;
  - [ ] bump `CONSENT_VERSION` in a dev build: a consenting reviewer reads
    *The consent text has changed: the next export asks you to agree
    again.*
- **Hand check of reviewers** (no agent has a window), with `pnpm tauri
  dev`, on a database that already holds an appraisal and a shown run:
  - [ ] the Evidence tab first asks for a name and expertise; then the
    earlier appraisal and shown runs are that reviewer's (not blind where
    a run had been shown);
  - [ ] the line above the tab reads *Appraising: ‹name›*, with no
    *Switch* while there is one reviewer;
  - [ ] add a second reviewer in Settings → *Reviewers*; relaunch: the
    tab asks *Who is appraising?* before it shows anything, once, and
    the reviewer who appraised last can *Choose* themselves;
  - [ ] as B, a paper A was shown offers the choice, lists none of A's
    shown runs, and *Appraise it yourself first* is blind; B's appraisal
    opens beside A's, and A's never shows for B;
  - [ ] after *Show the machine's verdict* as B, the paper's earlier
    unpaired runs are listed, A's paired run never;
  - [ ] *Switch* is disabled while a run goes or a note is being stored;
    while the prompt shows the paper has no highlight and no sentence
    can be marked; after a switch nothing of the other reviewer's stays
    on screen, and a switch back finds a step 1–2 draft as it was typed;
  - [ ] a rename and an expertise change in Settings show in the tab;
    a taken name (another case), a blank one and one of 81 characters
    are refused in words;
  - [ ] *Cancel* at the *Switch* prompt returns to the same reviewer's
    tab as it was; leaving the Evidence tab and coming back keeps it too;
  - [ ] a reviewer added at the tab's prompt is the one appraising; one
    added in Settings is not, and the tab still names the one before;
  - [ ] at phone width the prompt and the line fit.
- **Hand check of the reader's appraisal** (nobody ran `pnpm tauri dev` with
  a cloud model), on an open-access parallel RCT:
  - [ ] first open offers the choice; *Appraise it yourself first* shows the
    proposals while the machine line counts;
  - [ ] correct one outcome's CI and confirm; answer D1-D5 for each outcome
    with one override; nothing of the machine's verdict appears;
  - [ ] quit mid-way and reopen: answers kept, the machine continues;
  - [ ] *Save and compare*: differences marked, quotes highlight, the
    override's departure shown once;
  - [ ] change an answer: *After reveal 1*; then *Done revising*, and
    *Revise* again;
  - [ ] set it aside and start again: still blind;
  - [ ] mark a sentence: it shows outlined in compare;
  - [ ] type in the note box (it saves after a pause) and a step 1-2 draft
    survives a tab switch;
  - [ ] stop (or fail a request) mid-run, then *Show the machine's verdict*,
    then *Appraise it yourself*: it says not blind;
  - [ ] at phone width the switch shows; eyeball the outline across wrapped
    lines and the *Your appraisal | Machine runs* switch;
  - [ ] with a blind appraisal open, nothing in the tab serves the machine's
    run before *Save and compare* (any route that does now marks it not
    blind);
  - [ ] *N analysed* `12.5` is refused in the reader's words before confirm.
  - [ ] a dropped question in compare (PR #173; only a DB edit makes one:
    rename a paired run's `1.2` answer in `evidence_answers` to `1.0` and
    bump its `rob2_prompt_version`): the row comes after D1's known ones,
    says the rules no longer have it, shows the machine's answer beside
    *Not answered*, and is never *Differs*.
- **Sign off:** compare shows the open revision by default while one is
  open; design §6 says the first record (DECISIONS, *Evidence weight
  appraisal*).
- **Hand check of the Evidence weight tab** (plan 2 Task 5 Step 5; no agent
  has a window or a key), with `pnpm tauri dev` and a cloud model:
  - [ ] an open-access parallel RCT runs on first open, the status line
    showing each step's label;
  - [ ] *Stop* during outcome 1's D3, then *Continue*, finishes the run;
  - [ ] a citation click scrolls to the passage and highlights it, the
    current one dark, the others pale;
  - [ ] a crossover trial and a cohort study read *No method for this
    design yet*;
  - [ ] at phone width the *Evidence | Paper* switch replaces the split;
  - [ ] a run with a failed D5 second look shows the note beside the number;
  - [ ] open a run after a simulated re-pin (edit its `algorithm_version` in
    SQL): it shows in full with the earlier-rules label and only *Re-run*.
  - [ ] #165: break the newest run in SQL (`UPDATE evidence_runs SET kind =
    'assessed'` on a run holding only its design): the tab says *The latest
    evidence weight run cannot be read: …*, lists the earlier runs, does not
    run on its own, and *Assess the evidence weight* starts a new run.
  - [ ] #166: set a context-window limit in Settings just large enough for a
    new run to start: it stops after the outcomes, and the tab shows the
    *context window leaves no room* note with *Re-run* and no *Continue*;
    raise the limit and *Continue* is offered again and finishes the run.
- **Point `/nextsession` and `/fixall` at `docs/DECISIONS.md`** (PR #161's
  review): both skills name only HANDOVER and ROADMAP. Left to you, as these
  are the agent's own instructions.

- **Hand check of #149** (needs a real share; CI cannot hang one), with an
  unsandboxed `pnpm tauri dev` and the library on an SMB share: quit, mount
  the share, then stop its server (or pull the network cable of the server
  only); relaunch: the window comes within about 5 s, and the status line
  says the folder *did not answer within 5s … check that it is connected,
  then switch back to the app*, once (not again after *at launch:*). With the app running and the library reachable, stop the server and
  switch to the app: *Choose…* and *No library* in Settings answer within
  about 5 s (before, they hung). Start the server, switch back: the status
  line goes.

- **Click-through of the PRISMA tab** (PR #159; CI never clicks the window):
  - [ ] A run judged from the abstract still says *Judged from its abstract*
    beside its confidence (the field moved into the check).
  - [ ] A failed part names its error; Continue on an earlier incomplete run
    keeps that run shown and read-only, also after pressing Stop.
  - [ ] Switching between a history run and the current run shows the run
    picked last, with the text it was run on.
- **Hand check of oMLX** (PR #158), with oMLX running on `127.0.0.1:8000`:
  - [ ] Settings lists `omlx` with no key field; choosing it offers the
    server's models, `Inkling-2-Mini-oQ4e-mtp` preselected, and shows its
    maximum context window (1,048,576);
  - [ ] an Interrogator question and a PICO run answer, with citations;
  - [ ] with oMLX stopped, asking says the server cannot be reached.
- **Hand check of the curly-quote fallback** (#157), with deepseek-flash
  (which writes `“…”`, not `<q>`):
  - [ ] a quoted sentence from the paper becomes a `[n]` button that
    highlights it; a made-up one keeps its words and is listed as not found;
  - [ ] a quoted term (“per-protocol”) stays plain text, no citation;
  - [ ] while streaming, `“…”` show as plain text and change only when the
    turn completes.
- **Hand check of the PRISMA 2020 tab** (plan 2 Task 5 Step 5; no agent has
  a window or a key), with `pnpm tauri dev` and a cloud model:
  - [ ] open an open-access systematic review with meta-analysis, and one
    RCT;
  - [ ] the RCT shows *not suitable* with its rationale, and *Run anyway*
    runs it (and *Re-run* stays forced);
  - [ ] the review shows the key gaps and the highlights, click → scroll in
    the paper, current one dark, others pale;
  - [ ] *Stop* at part 2, then *Continue* finishes the run (a second
    *Continue* is not offered);
  - [ ] a narrow window (phone width) shows the *PRISMA | Paper* switch;
  - [ ] *Stop* during a *Continue* that retries a failed part: the part is
    still named *failed* with its reason (#151's final check);
  - [ ] a re-check shows *Checking key item … again…* while it runs;
  - [ ] a run whose model left items out (or answered some unasked, or was
    cut off) says so above the notes (*The model left out items …*, #152);
    a small model on a long review is the likeliest to.
- **Look over PR #133's texts** (the cases are hard to arrange by hand;
  the core tests pin the wording): a paper whose JATS cannot be read opens
  from the PDF beside it, with the notice *The document from ‹source› could
  not be read: …. The text is read from the PDF found beside it.*, again on
  a reopen; without that PDF, the *needs full text* reason ends with why.
  After a launch whose lost-bookmark reason was not saved, the status line
  and Settings end the unreachable reason with *; at launch: ‹that reason›*,
  with no older fault (since #134's fix, also *Move into library*, the
  clear's list and a switch's failure entries).
- **Look over PR #131's notices** (they need a database failure, so a
  click-through cannot arrange them; vitest pins the wording): with a
  reachable library and a launch note, the status line reads *The paper
  library: at launch, …* and Settings' caption ends *At launch, …*;
  choosing or clearing the library removes it. A settle failing partway
  reads *N files moved into the paper library, then moving stopped: …*.
- **Click-through of step 2c** (`pnpm dev`, a library holding a few
  papers): *Show the library's papers* lists each with its size and *used
  by this app*; *Remove file* on a PDF this app uses: the question says the
  text and conversations stay, *Keep it* removes nothing, *Remove* deletes
  it from the folder and the list; that paper's Original tab then says the
  file is no longer in the paper library; open the same PDF again: the tab
  works and the file is back in the folder. *Remove paper*: the folder is
  gone in Finder. A paper MedicalFactChecker also uses (once step 3 writes
  records) names it in the question. Delete a paper folder in Finder, then
  *Remove* it from a list shown before: refused, and the list is read again.
  While a removal runs, *Choose…* and *No library* are disabled; unplug the
  library's drive with the list shown, then *Read the list again*: the
  banner says why and the list goes. Since PR #141: rename a paper folder in
  Finder to `con` (or give it a leading space). *Read the list again* still
  lists it, with a `BadFolderName` problem. *Remove paper* and *Remove file*
  on it are both refused with *… Rename it in the file manager, then read
  the list again*, and the folder stays whole. Since PR #143: open that
  paper's Original tab (a reopen shows it only when the text must be
  re-derived) and the reason ends *Rename it in the paper library's folder
  with the file manager, then try again*; paste a new source into that
  paper and its waiting note ends the same way. Put a `records/x.json`
  holding `{` in a paper folder, and its list line reads *other users
  unknown (the scan could not account for every record)* and *Remove paper*
  asks with *… other apps may use it too.* A paper also kept by
  StudyAnalyzer on another Mac names that Mac in the list.
- **Click-through of PR #144** (`pnpm dev`, a library set): rename the
  library folder, paste a new paper (it waits), quit; rename the folder
  back, relaunch: the status line says *1 file moved into the paper
  library.* (before, the launch's report was lost). With Settings open,
  rename the folder away and back and switch to the app: the waiting list
  empties without leaving Settings. On Linux, *Choose…* a symlink to the
  library: Settings shows the real folder, and no paper is listed as left
  elsewhere.
- **Click-through of step 2b′** (a sandboxed build in `/Applications`):
  choose a folder, quit, relaunch: the library is reachable and a library
  PDF's Original tab opens; rename the folder while quit, relaunch: it is
  followed (Settings shows the new path); move it to the Trash while quit,
  relaunch: the status line says it is in the Trash (put it back, relaunch:
  reachable); delete it for good (`rm -r`) while quit, relaunch: the status
  line ends "at launch: …; choose the folder again"; choose another folder:
  the status line goes. *Choose…* a folder inside the Trash: refused. Since
  #126: a library on an SMB share, quit, unmount the share, relaunch: the
  window comes at once (no mount, no password), the status line says the
  share is not connected; connect it in Finder, switch back: the status line
  goes and a library PDF opens. Unplug a USB drive holding it the same way.
  Unsandboxed (`pnpm dev`), #130: put `x` in `library_bookmark` (`sqlite3`),
  relaunch: the library is reachable and the setting holds a new bookmark.
- **Click-through of steps 2a and 2b** (`pnpm dev`, unsandboxed): Settings
  → *Paper library*: a folder holding your own files is refused; *Choose…*
  an empty folder with *Move the N paper files kept in the app into it*
  ticked (*N files moved*, each paper in `papers/…` with a
  `records/studyanalyzer-….json`); open a PMID, a PDF and a paste (each
  lands there); the Original tab of a library PDF; rename the folder: the
  status line appears (on focus), a new paper opens with the *kept in the
  app for now* notice and is in the waiting list; rename it back and switch
  to the app: *1 file moved into the paper library.*; *Choose another…* with
  the copy ticked (the old folder unchanged); *Choose another…* without it
  (*Nothing was copied or moved.*; the Original tab of a PDF left behind
  names the old folder; the setting lists it under *Left in another library
  folder*, and choosing the old folder again empties that list, PR #128);
  *No library* with the copy ticked (`select place, count(*) from sources
  group by place` shows `app`).
- **PR #105's click-through** (done 2026-11-12 but for two items): a PICO
  quote the paper contradicts, listed with its reason (none came up), and a
  5xx or lost network ending in "The fault may be a passing one."
- **Click-through of PR #110**: type `ijms262110631` on the start screen. It
  should say `"ijms262110631" is not a valid PMID, DOI or PMC ID.`, while a
  bad `PMC…` value still names a PMC ID and a bad `10.…/…` one a DOI.

- **Click-through of phase 2b, under way** (2026-11-06): round 1 (local
  model: citations, follow-up, unanswerable question, status line, *Stop*)
  passed; no key is in the database (checked). Round 2 (2026-11-07) so far:
  PICO on `deepseek-flash` (fixed in PR #100, re-run passed) and the model
  menu (lists, choose, *Other…*, no-key note,
  *‹model› (not listed by ‹provider›)*).
  Next in round 2: one PICO run on the cloud model again (bmlib #696's quotes
  beside `reported: false`; #706's 600 s answer wait), a key saved → the
  list, then retrieval mode and the first download (the search model is not
  downloaded yet); one live Anthropic chat (sent no `temperature` since
  bmlib #709) and one live Gemini chat (bmlib #681's documented path, in
  our pin since #732). Keys go through bmlib's store: a key saved before
  still reads; with the keychain unreadable the Settings banner names the
  item and says what helps by kind (#689: damaged → a save replaces it;
  locked → unlock it, no save warning; an ask without a key adds the env
  var).

- **Approve the design**, or note what changes.
- **Decide bmlib #528 and #529** (not hit by plan 2b Task 4's measurement;
  `find_passage`: a superscript digit vs a
  plain one, and a quote whose seeds are all too common). Both touch how
  citations get accepted (§6.3).
- **Click through phase 2a** (plan Task 9 Step 5): open a PDF, a JATS file, a saved
  HTML page, a pasted Markdown text; a PMID with free full text and one
  without; Wi-Fi off for the unreachable path; dark mode. (#7's *Cancel* was
  clicked through on 2026-10-31 and works.)
- **The rest of phase 2b's click-through** (plan Task 10 Step 3), with `pnpm
  dev`, a real cloud model and a local Ollama model, beyond round 1
  (above): *Stop* during *Finding passages* and while a local model reads a
  long prompt (no text yet) (nothing stored, question kept; since bmlib
  PR #714 Ollama's log should show the request ending within about a
  second, not when the prompt is read);
  Wi-Fi off mid-stream and during the download (the offer stays to retry); a
  small context-window setting forcing retrieval (the download with *Cancel*,
  then *Finding passages*); a quote that fails to locate (ask for a
  paraphrase); *New conversation* and an earlier one (*on an earlier version
  of the text*); `needs_model` / `needs_api_key` opening Settings and *← Back*
  keeping the question; *Checking the search model…* and *Finding
  passages…* giving way to *Waiting for the model…* before the first text,
  and *Stopping…* (`applyEvent` is tested, its wiring is not); an unconfirmed text
  showing earlier conversations and the *Confirm above…* note, the box
  appearing on confirm, and no confirm button while an earlier text is shown; a PDF paper's
  *Original* tab; a narrow window for the phone switch; dark mode; quit with the search model loaded
  (no crash report) and reopen (everything still there); the Keychain prompt
  once per launch, not per provider; the key in Keychain Access, not in the
  database (`sqlite3 … "select * from settings"`); and the keychain in a
  sandboxed build.
- **Click through phase 2c** (plan Task 6 Step 3), with `pnpm dev`, a cloud
  model and a local Ollama model: an RCT from PMC (four verified parts; click
  → scroll, current dark, others pale; *Judged from its abstract*); a review
  (not suitable, rationale, *Run anyway*; then *Re-run* stays forced); a long
  paper on a small window (*Condensing the long paper, part n of m…*
  counting up, then *Reading the condensed paper…*; condensed
  caption, quotes still highlight; a question asked meanwhile is answered); *Stop* during condensation (nothing
  stored, *Extract PICO* offered); leaving the tab mid-run and back (the same
  run, no second); a double-click on *Extract PICO* (one run); Wi-Fi off
  during condensation (the error after the retries, the previous run kept);
  *Re-run* with another model (both listed); an earlier run on an older text
  (the banner's confirm held back); no model / no key (a message and a
  button, no jump to Settings); an unconfirmed text, then confirming it with
  the tab open (*Extract PICO* offered); a narrow window (*PICO | Paper*);
  dark mode; quit and reopen (the run shows at once, no new call); the check's
  findings line and *Mean confidence* (#60).
- **Click through phase 2d** (plan Task 7 Step 1; no agent could click the
  window), with a built, sandboxed app in `/Applications` (deep links work
  only there on macOS): choosing and dropping a file still opens and
  attaches; a `.studyanalyzer` file from the fixtures double-clicked with the
  app closed and again with it open (one window), dropped on the window, and
  sent by `open -a StudyAnalyzer file.studyanalyzer`; one double-clicked in
  Finder with the app closed (stored once, opened at mount: the
  early-opened queue); `open "studyanalyzer://open?pmid=…"` with the app
  closed and open; a hand-off while an answer streams and while a PICO run
  goes (it waits, then opens); one arriving while an error banner is shown
  (it waits until dismissed) and one while Settings is open (it waits until
  the user leaves); two in a row (the newest opens, the other is listed); a
  refused file on a cold start (the reason is shown and stays until
  dismissed); the identifiers-only link with no contact email (the email
  screen, then the lookup); quit with a hand-off pending, reopen (it opens);
  Finder shows the file type's name; dark mode. Once Linux or Windows can be
  run (#71): a second launch with a file while the first still starts (stored
  once); a second link while a link-launched app starts (both, once, #94); `studyanalyzer <file> studyanalyzer://open?pmid=…` (both received); `studyanalyzer 'studyanalyzer://[x'` (its refusal shown);
  an AppImage without xdg-utils (the registration dialog).
- **Decide: a hand-off arriving while Settings is open** waits until
  Settings is left (the plan said it would navigate away).
- **Decide bmlib #651**: whether the guard should catch a swap of named
  arms and a spelled-out number (then `MIN_QUOTE_SIMILARITY` can drop
  towards 0.98 and keep dropped-word quotes). #647 (PICO records a refused
  quote's reason) landed in PR #105.
- **Decide** (one line each; the issue holds the argument): **#20** MuPDF's licence and store distribution (blocks
  store submission only); **bmlib #560** how strict `assess_full_text` is
  (moves the shared fixture); **bmlib #561** should Rust's `chat()` retry as
  Python's SDKs do.
- **Decide how large `num_ctx` is on Ollama**: 2b sends the running window,
  often the model's full 131072, so a large local model may fail to load or
  spill to CPU. Sizing it from the prompt estimate could undercount (CJK,
  dense notation) and let Ollama cut the paper silently. Check it in the
  click-through first.
