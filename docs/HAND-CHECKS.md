# Hand checks owed

The checks no agent can run, so the maintainer's: each needs a window, a
model key, a save dialog or a real share. They moved here from `HANDOVER.md`
on 2026-12-20, each unchanged but for the run-mode note the next paragraph
says once. `HANDOVER.md` keeps the decisions the maintainer owes and points
here. Remove a check once it is done (note what it found in `HANDOVER.md` if
it filed an issue); add new ones at the top.

Each check runs in `pnpm tauri dev` (which `pnpm dev` also starts) unless it
names another build.

- **On the iPhone, once step 3 (the library) is built: bmlib's rule for the
  picked folder** (bmlib #1009, plan `2027-01-02-ios-2-bmlib-library-folder.md`;
  no app calls it yet). [ ] A first pick of *On My iPhone* makes
  `Paper library` there and says a library was made; [ ] a second app that
  picks *On My iPhone*, or `Paper library` itself, says it uses the one that
  is there; [ ] picking the `papers` folder of a library that holds a paper is
  refused in words; [ ] picking an **empty** folder inside the other app's
  library: note whether it is refused. Expected: it is not, since iOS hides
  the folders above the picked one, and the app says it made a new library.
  If it *is* refused, bmlib's DECISIONS (*A folder picked on a phone*) and its
  HANDOVER say otherwise and want correcting.
- **On the iPhone: phase 4's step 1** (plan
  `2027-01-01-ios-1-app-on-iphone.md`, Task 9; nothing of it has run on a
  phone). Build and install with `scripts/ios.sh phone` and
  `scripts/ios.sh install` (README, *Building from source*). The app's log is
  `Library/Application Support/com.bmlibrarian.studyanalyzer/logs/StudyAnalyzer.log`
  in its container (`xcrun devicectl device copy from … --domain-type
  appDataContainer`); on a phone its times are UTC.
  - The screen: [ ] the start screen keeps clear of the notch and the home
    bar, with no blank strip at the bottom; [ ] light and dark (in dark mode
    the status bar's clock on the light-blue bar was hard to read in the
    simulator); [ ] rotation, also with the keyboard up; [ ] the keyboard does
    not cover the question box, and the page does not stay scrolled after it
    goes; [ ] no *drop a file* hint; [ ] held upright, a paper's tabs take two
    or three rows and every one can be tapped, *Interrogator* included (the
    row used to run off both sides), and the page does not pan sideways;
    [ ] an iPad: the split layout, and *Chat | Paper* when narrow.
  - Reading and asking: [ ] save a model key, swipe the app away, open it and
    ask (the key is read back from the keychain); [ ] Settings offers no
    Ollama or oMLX; [ ] open a paper from Files, by identifier and by paste;
    [ ] a DOI typed with `--` in it arrives as typed (iOS turns two hyphens
    into a dash where it corrects text); [ ] ask, and tap a citation (it flips
    to *Paper*, scrolled to the highlighted place); [ ] run PICO; [ ] a long
    PDF's *Original* tab scrolls to its end and back without the app being
    ended.
  - The search model: [ ] a paper too long for the model's window offers the
    0.6 GB download, and on Wi-Fi it downloads and the answer follows;
    [ ] with Wi-Fi off, *Download* asks once more (*Download on mobile data*,
    *Not now*), and *Not now* downloads nothing; [ ] start the download on
    Wi-Fi and turn Wi-Fi off: it stops and says the device is on mobile data,
    and *Download* then asks; [ ] press *Download* and at once *Cancel*: the
    offer closes and nothing downloads; [ ] with an email set and no
    Retraction Watch copy, on mobile data the Overview says it waits for a
    network other than mobile data, and back on Wi-Fi the next Overview opened
    downloads it.
  - Runs and leaving the app: [ ] the screen stays on through a long answer
    (auto-lock at 30 seconds) and locks again after; [ ] leave the app during
    an answer for a minute and come back: it finished or goes on, and the log
    has *the app left the front with work running* and *is given back*;
    [ ] ask about a long paper that needs the search model and leave the app
    for five seconds **while it is indexing**: the answer follows, or the
    error can be understood (#255 expects "Could not find passages … norm is
    below 1e-12", as iOS refuses GPU work from an app not in front; note which
    on #255); [ ] leave it for ten minutes: what came back is an error like
    any failed request, and nothing is shown as complete that is not;
    [ ] swipe the app away during an answer: the next launch names the paper,
    and opening it puts the question back in its box; [ ] the same for PICO
    (*Open the paper to start it again*).
  - Files: [ ] after a PDF was opened from Files, `tmp/…-Inbox` in the app's
    container is empty; [ ] a `.studyanalyzer` file opened with the app from
    Files is received, and `Documents/Inbox` is empty after.
  - Measure with Instruments (`xcrun xctrace record`, *Activity Monitor*), the
    app and its web page together, and write both peaks into DECISIONS,
    *Phase 4*, and on #70: [ ] a paper that needs the search model, read from
    a PDF, with the *Original* tab open; [ ] a hand-off file near
    `MAX_HANDOFF_BYTES` (134 MiB). If iOS ends the app in either, that is the
    finding.
- **Import an appraisal file** (Settings → *Reviewers* → *Imported
  appraisals*), with one from *Export all*: [ ] the file dialog takes several
  files at once and offers only `.json`; [ ] each file is named with what it
  came to: imported, *already imported (‹date›)* for the same file again, and
  a reason for some other `.json`; [ ] *Cancel* says so and changes nothing;
  [ ] *← Back* and the email's *Save* are disabled while the dialog is open;
  [ ] *Remove* asks first, and the original file is still where it was;
  [ ] the list reads well in dark mode and in a narrow window; [ ] it works in
  the sandboxed build (the dialog's grant).
- **Open the released v0.3.0 as a reader would**: download the `.dmg` from the
  releases page in a browser and copy the app to `/Applications`. [ ] macOS
  blocks it as not notarised, not as *damaged*; [ ] *System Settings → Privacy
  & Security → Open Anyway* opens it, as the release notes say; [ ] a paper
  opened in an earlier unsandboxed build is still listed.
- **Look over the log file** (macOS:
  `~/Library/Logs/com.bmlibrarian.studyanalyzer/StudyAnalyzer.log`): ask a
  cloud model one question, then search the lines written since for `TRACE`
  and `ureq`. There are none, and the app's own lines are there.
- **Look over raised and lowered digits** (bmlib #952): open a paper read from
  JATS or HTML that prints an exponent, a formula and a superscript citation
  mark (`10⁻⁵`, `H₂O`, `mortality.¹²`). Take one not opened before, or with
  nothing pointing into it: a conversation, a citation or an appraisal mark
  keeps the stored text, which reads `10-5`. [ ] the paper pane draws each at a
  size that reads, in light and dark; [ ] a highlight covers them; [ ] the model
  quotes the exponent as printed and the quote is cited.
- **Look over #202 point 4's note** (it needs a paired run whose counts
  cannot be read, which a click-through cannot arrange: the database is WAL,
  so a held lock stops no read; the tests pin the event and the words):
  under the blinded appraisal's bar, and under *The machine's assessment* on
  the Overview, *The run's progress could not be read just now, so the count
  may be behind. The run itself goes on.*, gone with the next count. The
  reason is in the log only (it may quote what the run found).
- **Hand check of bmlib #876's note** (a model that names a wrong registry
  ID is hard to arrange, so edit a stored run: in
  `transparency_steps.reply_json` change one digit of a registry ID's `id`
  that has a located quote): the Transparency tab shows the ID with *(its
  quote does not give this ID)*, its `[n]` button still highlights the
  sentence, and the paper's real ID is listed under *In the text, but not
  among the IDs taken from the model*.
- **Hand check of #192, #202, #204 and #206**: make one Evidence domain fail
  mid-run (a model that answers it unreadably, or the network cut for that
  step only): [ ] the bar reads *n of m steps, 1 failed* and its fill counts
  the failed step; [ ] a step held in retries reads *taking longer than
  expected* once it has taken 5 times the average step, and the next step
  brings back *about … left*; [ ] a run's first step held for 10 minutes
  reads it too (#202); [ ] a blinded appraisal whose first step condenses a
  long paper for more than 10 minutes does not, while its batches come in;
  [ ] (#204) a PRISMA run on a long review whose suitability check condenses
  for minutes estimates the parts left from part 1's time alone, not the
  check's, and a stuck part 2 is flagged after 5 times part 1; a *Continue*
  of an Evidence run stopped during an outcome's D5 shows no estimate until
  a real step has settled, and does not read *taking longer than expected*
  before 10 minutes with no event; (#206) after an RoB 2 escalation that was
  not needed the bar keeps its estimate (or shows none before a real step
  has settled), and does not drop to *under a minute left* because of it; a
  healthy step of 2 to 3 minutes after a few short ones does not read
  *taking longer than expected*.
- **Hand check of #197** (a paper with two models' transparency runs): open
  the Transparency tab, switch to the Overview while it still loads, click
  the Transparency row's cell of the model whose run is not the newest: the
  tab shows the run clicked. (PRISMA opens on a run only by an axis of a
  radar with one run.)
- **Hand check of the transparency axis** (a paper with an Evidence or
  PRISMA run): [ ] every radar has *Transparency* beside *Retraction*, and a
  model with a complete transparency run has a point there; [ ] a model
  without one has a gap (a dashed span, no fill) and its cell reads *No
  transparency run on this version of the text*; [ ] the row's cell reads
  the percentage and the ties (*80 % · Industry ties: …* or *No industry
  ties declared*), and a click opens that run in the Transparency tab; [ ] a
  run with a claim whose quote was not found says so after the percentage
  (*60 % · 2 of its claims could not be checked against the paper · …*); [ ]
  the axis label opens the tab; [ ] a paper with a transparency run and no
  other run lists it (*Transparency, ‹model›: …*) with no radar; [ ] a blind
  reviewer's hidden model stays hidden and its transparency run is listed
  under the radar, or on its own when nothing else is drawn; [ ] a run
  stopped part-way reads *Run not complete*, and one with a failed step *Run
  not complete: a step failed*; [ ] never seen yet: the label's place with
  nine or ten axes.
- **Hand check of the Transparency tab**: [ ] first open runs once, five
  chips with `[n]` buttons highlighting the paper; [ ] a long paper
  condenses, then re-checks each *not reported*; [ ] facts under their
  statements, the ties line, an ID the model missed; [ ] Stop on a long
  paper after its first step: the statements left read *Not final*, the ties
  line *Not complete*, then *Continue* finishes them; [ ] the Overview shows
  the bar; [ ] #195: break an earlier run in SQL (`UPDATE transparency_steps
  SET status = 'done', reply_json = '{"statements": 1}' WHERE run_id = …`)
  and open it from *Earlier runs*: no banner, the tab says *That
  transparency run cannot be read: …. It is kept.* above the run still
  shown, and the note goes when another run is opened.
- **Hand check of the run progress bars**:
  - [ ] an Evidence run: *Step 1*, *Step 2* with a moving bar, then *n of m
        steps* filling; *about … left* once the third step begins;
  - [ ] a PRISMA run: *Part k of n* and the bar; a PICO run: a moving bar,
        the start and elapsed time, no estimate;
  - [ ] the Overview while a run goes shows its bar, and the radar reloads
        when it ends; two runs at once show two bars;
  - [ ] a blind appraisal's paired run: counts and times only, in its pane
        and on the Overview.
- **Hand check of the retraction axis**:
  - [ ] a first launch with a contact email downloads the export (~65 MB);
        the Overview reads *Waiting…* until it is built, then a verdict;
  - [ ] with lite's copy already in the library, it is used, not downloaded
        again;
  - [ ] Wi-Fi off: the window's status line names the failure, the axis
        reads *Crossref could not be reached*, and nothing loops;
  - [ ] a retracted paper (DOI `10.1016/S0140-6736(20)31180-6`) reads
        *Retracted* with its notice;
  - [ ] no contact email: the axis says to set one; setting it starts the
        download at the next Overview, also when a stale copy is in use (the
        status line said it is out of date);
  - [ ] PubMed unreachable on a paper's first check: the error banner names
        the label lookup, and the axis reads *unchecked* with *PubMed's
        label not looked up yet*, never *Clear*;
  - [ ] a paper without a DOI: *unchecked*, the reason named;
  - [ ] a damaged stored failure (quit;
        `sqlite3 … "insert or replace into settings (key, value) values ('retraction_watch_failed', '{')"`;
        relaunch with a contact email and a copy older than 35 days, or
        none): the status line says the record of the last failed download
        could not be read and was removed, and the download goes ahead.
- **Hand check of the Overview tab** (nobody has seen a radar on screen):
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
        radars (3 categories on some axes, 4 on certainty), phone width,
        dark mode.
- **Hand check of the Agreement screen** (seen only in a browser with a mocked
  backend), on a database with a saved appraisal and an imported file of
  another reviewer on the same paper:
  - [ ] Papers → *Agreement*: the notice says how many papers; *Back* marks
        nothing (it is asked again); *Open* shows the report, and the next
        opening goes straight to it;
  - [ ] each comparison (*machines with humans*, *machines with machines*,
        *humans with humans*) shows its tables or what is missing; *Raters*
        narrows to one rater and to one pair;
  - [ ] a row opens to its counts; the figures match those of bmlib's Python
        `agreement_report` on the imported files and the reviewer's own
        *Export all*;
  - [ ] a paper only the file holds, opened here afterwards: Evidence says the
        appraisal will not count as blind, and it is headed *(not blind)*;
  - [ ] a blind appraisal open on a paper a file holds: the screen names the
        paper and shows nothing else; once it is saved the notice comes, and
        *Open* shows the report;
  - [ ] as a second reviewer the notice comes again, also when *Switch* is
        used right after the first one's report;
  - [ ] a damaged import (append a space to its `content` in
        `imported_appraisal_files`): the message says which file, and *Try
        again* is there; with the file removed in Settings, *Back* opens the
        screen and the message is gone;
  - [ ] many machines, long model names, dark mode.
- **Hand check of the export**, on a database that holds a saved appraisal
  and a shown run:
  - [ ] Settings → *Reviewers* shows *Export of appraisals* for the reviewer
        appraising now; with two reviewers and none chosen this launch it
        says to choose first;
  - [ ] *Export my appraisals* first shows the consent text, the name tick
        (off) and *I agree* / *Not now*; *Not now* exports nothing;
  - [ ] *I agree* opens the save dialog with
        `studyanalyzer-appraisals-‹date›T‹time›Z.json` suggested; the file
        holds the appraisal, its paired run and the shown run, no `name`,
        and no paper text beyond the quotes (bmlib's Python
        `read_appraisal_file`, on bmlib main, reads it);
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
- **Hand check of #183**: confirm steps 1–2 of an appraisal and at once
  click *Settings*: no run goes (no status line, *Choose* is not refused as
  *still assessing*); back in the Evidence tab the paired run goes on.
- **Hand check of #177 point 4** (two reviewers): type a note in the
  Evidence tab and at once click *Settings*, then *Choose* the other
  reviewer: no error, and back as the first reviewer the note is there. The
  first click on *Settings* after typing works (it is not swallowed). Type a
  note, click *← Papers* and open the paper again at once: the box shows the
  note.
- **Hand check of phase 4's follow-ups** (two reviewers, a paper with a
  judged run):
  - [ ] as a reviewer never shown it, the tab opens on the choice; *Show the
        machine's verdict* shows the run (now marked), and *← Current run*
        and *Assess* behave as before; *Appraise it yourself first* is
        blind;
  - [ ] beside a revealed appraisal, *Machine runs* shows the paired run,
        and a newer run made by the other reviewer is served then (marked);
  - [ ] rename a reviewer who ticked *My display name may be included*:
        Settings says under the reviewers that the rename withdrew the
        consent, the export says *No consent given yet*, and the next export
        asks again; a rename of one who did not tick it keeps their consent;
  - [ ] make *Show the machine's verdict* fail (e.g. lock the database with
        `sqlite3 … "begin exclusive"` held open): the error shows and the
        tab is back at the choice, whose button tries again;
  - [ ] bump `CONSENT_VERSION` in a dev build: a consenting reviewer reads
        *The consent text has changed: the next export asks you to agree
        again.*
- **Hand check of reviewers**, on a database that already holds an appraisal
  and a shown run:
  - [ ] the Evidence tab first asks for a name and expertise; then the
        earlier appraisal and shown runs are that reviewer's (not blind
        where a run had been shown);
  - [ ] the line above the tab reads *Appraising: ‹name›*, with no *Switch*
        while there is one reviewer;
  - [ ] add a second reviewer in Settings → *Reviewers*; relaunch: the tab
        asks *Who is appraising?* before it shows anything, once, and the
        reviewer who appraised last can *Choose* themselves;
  - [ ] as B, a paper A was shown offers the choice, lists none of A's shown
        runs, and *Appraise it yourself first* is blind; B's appraisal opens
        beside A's, and A's never shows for B;
  - [ ] after *Show the machine's verdict* as B, the paper's earlier
        unpaired runs are listed, A's paired run never;
  - [ ] *Switch* is disabled while a run goes or a note is being stored;
        while the prompt shows the paper has no highlight and no sentence
        can be marked; after a switch nothing of the other reviewer's stays
        on screen, and a switch back finds a step 1–2 draft as it was typed;
  - [ ] a rename and an expertise change in Settings show in the tab; a
        taken name (another case), a blank one and one of 81 characters are
        refused in words;
  - [ ] *Cancel* at the *Switch* prompt returns to the same reviewer's tab
        as it was; leaving the Evidence tab and coming back keeps it too;
  - [ ] a reviewer added at the tab's prompt is the one appraising; one
        added in Settings is not, and the tab still names the one before;
  - [ ] at phone width the prompt and the line fit.
- **Hand check of the reader's appraisal** (never run with a cloud model),
  on an open-access parallel RCT:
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
        rename a paired run's `1.2` answer in `evidence_answers` to `1.0`
        and bump its `rob2_prompt_version`): the row comes after D1's known
        ones, says the rules no longer have it, shows the machine's answer
        beside *Not answered*, and is never *Differs*.
- **Hand check of the Evidence weight tab** (plan 2 Task 5 Step 5) and a
  cloud model:
  - [ ] an open-access parallel RCT runs on first open, the status line
        showing each step's label;
  - [ ] *Stop* during outcome 1's D3, then *Continue*, finishes the run;
  - [ ] a citation click scrolls to the passage and highlights it, the
        current one dark, the others pale;
  - [ ] a crossover trial and a cohort study read *No method for this design
        yet*;
  - [ ] at phone width the *Evidence | Paper* switch replaces the split;
  - [ ] a run with a failed D5 second look shows the note beside the number;
  - [ ] #241: break an earlier run in SQL (`UPDATE evidence_runs SET
        rob2_prompt_version = 'x' WHERE id = …`) and open it from *Earlier
        runs*: no banner, the tab says *That evidence weight run cannot be
        read: …. It is kept.* above the run still shown (check its spacing
        under the side switch), and the note goes when another run is
        opened;
  - [ ] bmlib #956 (a run made on the pin `0b384a3a` or later; an earlier
        run keeps what it stored), on a trial whose D5 lists an *Other
        measurement* that had a second look. Where it reads *A second look
        found:* or *A second look found nothing more.*, a quote that look
        lost is listed under the measurement's *Not found in the paper* or
        *Contradicted by the paper* (with its reason), after the first
        look's. Where the second look failed because none of its quotes was
        found, the note on D5 and beside the number names each quote and
        why. Since bmlib #960 and #958 (the pin `2e032dba` or later) the note
        may name two refusals (`2 replies could not be read: reply 1: …;
        reply 2: …`) and a passage found beside `found: false`: note whether
        so long a note reads badly. Note whether a quote both looks lost is
        listed twice (nothing dedups), and whether that reads badly;
  - [ ] open a run after a simulated re-pin (edit its `algorithm_version` in
        SQL): it shows in full with the earlier-rules label and only
        *Re-run*.
  - [ ] #165: break the newest run in SQL (`UPDATE evidence_runs SET kind =
        'assessed'` on a run holding only its design): the tab says *The
        latest evidence weight run cannot be read: …*, lists the earlier
        runs, does not run on its own, and *Assess the evidence weight*
        starts a new run.
  - [ ] #166: set a context-window limit in Settings just large enough for a
        new run to start: it stops after the outcomes, and the tab shows the
        *context window leaves no room* note with *Re-run* and no
        *Continue*; raise the limit and *Continue* is offered again and
        finishes the run.
- **Hand check of #149** (needs a real share; CI cannot hang one), with an
  unsandboxed `pnpm tauri dev` and the library on an SMB share: quit, mount
  the share, then stop its server (or pull the network cable of the server
  only); relaunch: the window comes within about 5 s, and the status line
  says the folder *did not answer within 5s … check that it is connected,
  then switch back to the app*, once (not again after *at launch:*). With
  the app running and the library reachable, stop the server and switch to
  the app: *Choose…* and *No library* in Settings answer within about 5 s
  (before, they hung). Start the server, switch back: the status line goes.
- **Click-through of the PRISMA tab** (PR #159; CI never clicks the window):
  - [ ] A run judged from the abstract still says *Judged from its abstract*
        beside its confidence (the field moved into the check).
  - [ ] A failed part names its error; Continue on an earlier incomplete run
        keeps that run shown and read-only, also after pressing Stop.
  - [ ] Switching between a history run and the current run shows the run
        picked last, with the text it was run on.
- **Hand check of oMLX** (PR #158), with oMLX running on `127.0.0.1:8000`:
  - [ ] Settings lists `omlx` with no key field; choosing it offers the
        server's models, `Inkling-2-Mini-oQ4e-mtp` preselected, and shows
        its maximum context window (1,048,576);
  - [ ] an Interrogator question and a PICO run answer, with citations;
  - [ ] with oMLX stopped, asking says the server cannot be reached.
- **Hand check of the curly-quote fallback** (#157), with deepseek-flash
  (which writes `“…”`, not `<q>`):
  - [ ] a quoted sentence from the paper becomes a `[n]` button that
        highlights it; a made-up one keeps its words and is listed as not
        found;
  - [ ] a quoted term (“per-protocol”) stays plain text, no citation;
  - [ ] while streaming, `“…”` show as plain text and change only when the
        turn completes.
- **Hand check of the PRISMA 2020 tab** (plan 2 Task 5 Step 5) and a cloud
  model:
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
        cut off) says so above the notes (*The model left out items …*,
        #152); a small model on a long review is the likeliest to.
- **Look over PR #133's texts** (the cases are hard to arrange by hand; the
  core tests pin the wording): a paper whose JATS cannot be read opens from
  the PDF beside it, with the notice *The document from ‹source› could not
  be read: …. The text is read from the PDF found beside it.*, again on a
  reopen; without that PDF, the *needs full text* reason ends with why.
  After a launch whose lost-bookmark reason was not saved, the status line
  and Settings end the unreachable reason with *; at launch: ‹that reason›*,
  with no older fault (since #134's fix, also *Move into library*, the
  clear's list and a switch's failure entries).
- **Look over PR #131's notices** (they need a database failure, so a
  click-through cannot arrange them; vitest pins the wording): with a
  reachable library and a launch note, the status line reads *The paper
  library: at launch, …* and Settings' caption ends *At launch, …*; choosing
  or clearing the library removes it. A settle failing partway reads *N
  files moved into the paper library, then moving stopped: …*.
- **Click-through of step 2c** (`pnpm dev`, a library holding a few papers):
  *Show the library's papers* lists each with its size and *used by this
  app*; *Remove file* on a PDF this app uses: the question says the text and
  conversations stay, *Keep it* removes nothing, *Remove* deletes it from
  the folder and the list; that paper's Original tab then says the file is
  no longer in the paper library; open the same PDF again: the tab works and
  the file is back in the folder. *Remove paper*: the folder is gone in
  Finder. A paper MedicalFactChecker also uses (once step 3 writes records)
  names it in the question. Delete a paper folder in Finder, then *Remove*
  it from a list shown before: refused, and the list is read again. While a
  removal runs, *Choose…* and *No library* are disabled; unplug the
  library's drive with the list shown, then *Read the list again*: the
  banner says why and the list goes. Since PR #141: rename a paper folder in
  Finder to `con` (or give it a leading space). *Read the list again* still
  lists it, with a `BadFolderName` problem. *Remove paper* and *Remove file*
  on it are both refused with *… Rename it in the file manager, then read
  the list again*, and the folder stays whole. Since PR #143: open that
  paper's Original tab (a reopen shows it only when the text must be
  re-derived) and the reason ends *Rename it in the paper library's folder
  with the file manager, then try again*; paste a new source into that paper
  and its waiting note ends the same way. Put a `records/x.json` holding `{`
  in a paper folder, and its list line reads *other users unknown (the scan
  could not account for every record)* and *Remove paper* asks with *… other
  apps may use it too.* A paper also kept by StudyAnalyzer on another Mac
  names that Mac in the list.
- **A disguised title** (the re-pin to bmlib 0.15.0): in a test library, set
  the `title` in every `records/*.json` of one paper folder to `"\u202e"`.
  *Show the library's papers* names the paper by its folder and still says
  who uses it, and the note under the list says *The library scan also found
  N odd things:* with a `BidiControl` for each record.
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
- **Click-through of steps 2a and 2b** (`pnpm dev`, unsandboxed): Settings →
  *Paper library*: a folder holding your own files is refused; *Choose…* an
  empty folder with *Move the N paper files kept in the app into it* ticked
  (*N files moved*, each paper in `papers/…` with a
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
  menu (lists, choose, *Other…*, no-key note, *‹model› (not listed by
  ‹provider›)*). Next in round 2: one PICO run on the cloud model again
  (bmlib #696's quotes beside `reported: false`; #706's 600 s answer wait),
  a key saved → the list, then retrieval mode and the first download (the
  search model is not downloaded yet); one live Anthropic chat (sent no
  `temperature` since bmlib #709) and one live Gemini chat (bmlib #681's
  documented path, in our pin since #732). Keys go through bmlib's store: a
  key saved before still reads; with the keychain unreadable the Settings
  banner names the item and says what helps by kind (#689: damaged → a save
  replaces it; locked → unlock it, no save warning; an ask without a key
  adds the env var).
- **Click through phase 2a** (plan Task 9 Step 5): open a PDF, a JATS file,
  a saved HTML page, a pasted Markdown text; a PMID with free full text and
  one without; Wi-Fi off for the unreachable path; dark mode. (#7's *Cancel*
  was clicked through on 2026-10-31 and works.)
- **The rest of phase 2b's click-through** (plan Task 10 Step 3), with
  `pnpm dev`, a real cloud model and a local Ollama model, beyond round 1
  (above): *Stop* during *Finding passages* and while a local model reads a
  long prompt (no text yet) (nothing stored, question kept; since bmlib PR
  #714 Ollama's log should show the request ending within about a second,
  not when the prompt is read); Wi-Fi off mid-stream and during the download
  (the offer stays to retry); a small context-window setting forcing
  retrieval (the download with *Cancel*, then *Finding passages*); a quote
  that fails to locate (ask for a paraphrase: *1 quote could not be cited
  from the paper*, the quote and how close it came); *New conversation* and
  an earlier one (*on an earlier version of the text*); `needs_model` /
  `needs_api_key` opening Settings and *← Back* keeping the question;
  *Checking the search model…* and *Finding passages…* giving way to
  *Waiting for the model…* before the first text, and *Stopping…*
  (`applyEvent` is tested, its wiring is not); an unconfirmed text showing
  earlier conversations and the *Confirm above…* note, the box appearing on
  confirm, and no confirm button while an earlier text is shown; a PDF
  paper's *Original* tab; a narrow window for the phone switch; dark mode;
  quit with the search model loaded (no crash report) and reopen (everything
  still there); the Keychain prompt once per launch, not per provider; the
  key in Keychain Access, not in the database (`sqlite3 … "select * from
  settings"`); and the keychain in a sandboxed build.
- **Click through phase 2c** (plan Task 6 Step 3), with `pnpm dev`, a cloud
  model and a local Ollama model: an RCT from PMC (four verified parts;
  click → scroll, current dark, others pale; *Judged from its abstract*); a
  review (not suitable, rationale, *Run anyway*; then *Re-run* stays
  forced); a long paper on a small window (*Condensing the long paper, part
  n of m…* counting up, then *Reading the condensed paper…*; condensed
  caption, quotes still highlight; a question asked meanwhile is answered);
  *Stop* during condensation (nothing stored, *Extract PICO* offered);
  leaving the tab mid-run and back (the same run, no second); a double-click
  on *Extract PICO* (one run); Wi-Fi off during condensation (the error
  after the retries, the previous run kept); *Re-run* with another model
  (both listed); an earlier run on an older text (the banner's confirm held
  back); no model / no key (a message and a button, no jump to Settings); an
  unconfirmed text, then confirming it with the tab open (*Extract PICO*
  offered); a narrow window (*PICO | Paper*); dark mode; quit and reopen
  (the run shows at once, no new call); the check's findings line and *Mean
  confidence* (#60).
- **Click through phase 2d** (plan Task 7 Step 1), with a built, sandboxed
  app in `/Applications` (deep links work only there on macOS): choosing and
  dropping a file still opens and attaches; a `.studyanalyzer` file from the
  fixtures double-clicked with the app closed and again with it open (one
  window), dropped on the window, and sent by
  `open -a StudyAnalyzer file.studyanalyzer`; one double-clicked in Finder
  with the app closed (stored once, opened at mount: the early-opened
  queue); `open "studyanalyzer://open?pmid=…"` with the app closed and open;
  a hand-off while an answer streams and while a PICO run goes (it waits,
  then opens); one arriving while an error banner is shown (it waits until
  dismissed) and one while Settings is open (it waits until the user
  leaves); two in a row (the newest opens, the other is listed); a refused
  file on a cold start (the reason is shown and stays until dismissed); the
  identifiers-only link with no contact email (the email screen, then the
  lookup); quit with a hand-off pending, reopen (it opens); Finder shows the
  file type's name; dark mode. Once Linux or Windows can be run (#71): a
  second launch with a file while the first still starts (stored once); a
  second link while a link-launched app starts (both, once, #94);
  `studyanalyzer <file> studyanalyzer://open?pmid=…` (both received);
  `studyanalyzer 'studyanalyzer://[x'` (its refusal shown); an AppImage
  without xdg-utils (the registration dialog).
