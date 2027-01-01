# StudyAnalyzer on iPhone and iPad

_Design, 2027-01-01. Status: approved by the maintainer 2027-01-01. The iOS
half of phase 4 of `2026-10-21-studyanalyzer-design.md` (MAIN). It extends
`2026-11-13-shared-paper-library-design.md` (LIB) to iOS. Both apply where this
says nothing._

## 1. Why

The moment StudyAnalyzer exists for (MAIN §1) also happens on a phone: a paper
found in MedicalFactChecker, an abstract that does not answer, a PICO and a
question that do, with the passage highlighted.

The maintainer's goal for storage: **as little stored or downloaded twice as
possible**. A paper MedicalFactChecker holds on the phone is not fetched or
kept again by StudyAnalyzer.

## 2. Goals, non-goals, anti-goals

**Goals**

- On iPhone and iPad: open a paper (file, paste, identifier, hand-off), ask
  about it, get its PICO, see each citation in the paper.
- One paper library on the device, shared by StudyAnalyzer and
  MedicalFactChecker.
- *Open in StudyAnalyzer* in MedicalFactChecker on iOS, one tap for a paper
  the library holds.

**Non-goals (this version)**

- **The other tabs tuned for touch.** Evidence weight, PRISMA, Transparency,
  Overview and Agreement stay visible and run; marking a sentence by touch,
  and appraising, are not checked or changed.
- Exporting and importing appraisals: refused in words, as now.
- A library in iCloud Drive or another provider (§4.4).
- Models on a server of the user's own (Ollama, oMLX): it needs an address
  setting, which comes later.
- App Store or TestFlight: blocked on #20 (MuPDF's licence). This version is
  installed from Xcode on the maintainer's devices.
- Android: its own design (§8).

**Anti-goals** (failure even if it works): MAIN's and LIB's, above all

- a paper lost because an app was deleted, or iOS cleared a cache;
- a second library made without the user being told;
- a run cut off by iOS that looks finished.

## 3. Decided in conversation (2027-01-01)

- The first version is *read and ask*, with the shared library in it.
- The shared storage is the **folder the user picks in Files**, as LIB §3
  decided, not a container hidden between the apps (App Group).
- It was tried first, with two throwaway apps on the maintainer's iPhone
  (`spikes/library-phone/FINDINGS.md`): it works. Not seen yet, and checked with
  the same test apps before step 3 (§9): after a restart of the phone, and
  after one of the two apps is deleted.

Proposed in the conversation, not objected to: one app for iPhone and iPad; a
link for what the library holds, the share sheet for the rest; the screen kept
awake in a run; hosted models only.

## 4. The library on iOS

### 4.1 Which folder

iOS's folder picker makes no folders, so the app makes the library's folder.
Given the folder the user picked, in this order:

1. it is a library (it holds the marker): use it;
2. its subfolder **`Paper library`** is a library: use that;
3. otherwise make `Paper library` inside it, and a library in that.

An empty folder is not made a library itself, as it is on the desktop (LIB
§4.1): *On My iPhone* can be empty, and would then become one. *My call.* A
`Paper library` that holds other things and no marker is refused, as on the
desktop, and so is a folder inside a library (its `papers`, say), which would
otherwise get a library within the library.

Two apps must come to the same answer, so the rule and the name live in
**bmlib** (Rust and Python, shared fixture, and `bmlib-ffi` for
MedicalFactChecker). The desktop's rule does not change.

### 4.2 Choosing it

Each app's *Library folder* setting says what to pick: **On My iPhone** (or *On
My iPad*), the same in both apps. After a choice the app says which of the two
happened:

- *Using the paper library in …, with N papers.*
- *Made a new paper library in …. If another app on this device has one
  already, choose that folder instead.*

**Refused, in words:** a folder inside an app's own area, since iOS deletes it
with that app; and a folder in iCloud Drive or another provider (§4.4). *My
call:* refused, not only warned about, because a warning is easily tapped away
and the loss is for good. How to recognise each is the builder's, and is
checked on the phone.

Without a library each app keeps working on its own storage (LIB §4.1). When a
link arrives and no library is set, StudyAnalyzer's screen for that paper
offers the setting once; it does not nag.

### 4.3 Keeping it

A bookmark **of the folder the user picked**, made without options, kept where
the Mac app keeps its own and resumed at launch and when the app comes to the
front. Resuming finds the library in it by rules 1 and 2 of §4.1 and **never
makes one**: a library that is gone is reported, not replaced by an empty one.

What the Mac does when a folder cannot be reached (LIB §4.6: open now, move
later, say so) holds here. Its test for a refused access does not: both Mac
apps ignore a refusal outside macOS's sandbox, which they know by a variable
iOS is not expected to set. On iOS a refused access is always a lost folder.

The database stays in the app's own container; only papers are in the library.

**What one device does to its library must not change another's papers.**
MedicalFactChecker keeps its library state (digest, kind, *waiting*, note, PDF
path) in `Document`, which iCloud syncs when the user turns sync on, and the
Mac and iOS apps share that store. So on a phone with a library of its own,
*Stop using* or the manual clear would mark the Mac's papers as gone. That
state becomes each device's own, which also changes the Mac app; the Mac's
present state is carried over. The digest and kind may still sync as a hint
(LIB §5.3). *My call*, as the other way loses track of papers.

### 4.4 iCloud Drive, later

One library for the Mac and the phone would save the most, but iOS may take a
file off the phone to save space. bmlib reports such a file as *not downloaded*
rather than waiting for it, so the app would need a way to fetch it, and that
needs its own test on a phone.

## 5. From MedicalFactChecker to StudyAnalyzer

*Open in StudyAnalyzer*, on the paper's card and in the full-text viewer:

| The paper | What is sent |
|---|---|
| has an identifier, and the library holds its **JATS or PDF** | the **link**, `studyanalyzer://open?…` |
| StudyAnalyzer can fetch it itself (LIB §3: its text came from JATS, and the phone is online) | the **link** |
| anything else with a text or a file | a **hand-off file**, through the share sheet |
| only identifiers | the **link** |

- This amends LIB §5.4's *always a file*, **on iOS only**. Its reasons were the
  title and sender's name a file carries, and a macOS limit on links. On iOS a
  file costs the share sheet, and the title comes from the lookup.
- **A link opens as it does today**: its identifiers go through the usual
  lookup, which looks in the library first. With JATS there it asks the network
  nothing for the text; with a PDF there it still looks for JATS first (LIB
  §4.5), then uses that PDF. bmlib's lookup reads only those two kinds from the
  library, though LIB §4.5 names the others too; a paper held only as HTML,
  Markdown or text is therefore sent as a file.
- **The first link asks for the contact email** if none is set, as any lookup
  does; the paper waits and opens once it is given. One tap from then on.
- **MedicalFactChecker cannot tell** whether StudyAnalyzer uses the same
  library. If it does not, StudyAnalyzer fetches the paper, or says it found no
  full text. So a menu item beside the button, *Send the file…*, always sends
  the hand-off file where there is a text or a file to send.
- StudyAnalyzer not installed: the link fails to open, and the card says so.

**No copies left behind.** iOS gives an opened or picked file to the app as a
copy. StudyAnalyzer deletes that copy once its bytes are stored, and at launch
any left by a crash. MedicalFactChecker deletes its hand-off files as on the
Mac.

## 6. The app on iOS

- **One app** for iPhone and iPad, iOS 17 or later (as MedicalFactChecker). The
  layout is by width, as now: below 700 px the *Chat | Paper* switch, above it
  both.
- **Checked on the phone, and fixed where wrong:** the notch and home bar, the
  keyboard over the question box, tapping a citation (flips to *Paper*,
  scrolled to it), dark mode, rotation, and the *Original* tab on a long PDF.
- **The search model** is Q8_0 (decided, DECISIONS *Phase 4*), fetched only
  when a paper does not fit the model's window, after the consent the app asks
  for today. Its file is kept out of the device's backup: it is 0.6 GB and can
  be fetched again.
- **Mobile data.** On a network iOS calls expensive, the model's download asks
  once more, and the automatic Retraction Watch refresh waits for another
  network, saying so where its status is shown. This settles what the
  retraction design left to phase 4. *My call.*
- **Models:** providers that run on the same computer are not offered. API
  keys are in the iOS keychain (bmlib #998).
- **Runs and leaving the app.** While a run or an answer is in progress the
  screen does not lock by itself, and on leaving the app asks iOS for the short
  time it grants. What iOS cuts off after that is a failed request like any
  other: PRISMA and Evidence weight keep their finished parts and offer
  *Continue*; PICO and an answer say they were interrupted and offer to start
  again. Nothing is shown as complete that is not. If iOS ends the app
  altogether, the next launch says what was interrupted, with the question back
  in its box. *My call*: today a question is stored only once it is answered,
  so it would vanish without a word.
- **Memory.** When iOS warns that memory is short, the search model is unloaded
  unless it is in use, and loaded again when next needed.
- **What iOS cannot do is not offered** (drag and drop), or is refused in words
  (export, import).

## 7. Approaches considered

**Sharing papers.** (a) *The folder picked in Files*: chosen. (b) *An App
Group*: nothing to set up, but iOS deletes it with the last of the apps, the
user cannot see it or back it up by hand, and LIB rejected it on the Mac.
(c) *Each app its own storage*: every paper twice.

**Sending a paper.** (a) *The link, with the file as the fallback*: chosen. One
tap and no copy whenever the library holds the paper. (b) *Always the share
sheet*: one rule, but an extra tap and a passing copy each time. (c) *Always
the link*: loses a text the library does not hold.

**The app itself.** The same Tauri app built for iOS. A separate Swift app
would repeat the whole frontend; MAIN §1 settled on Tauri.

## 8. Android

Nothing here stands in its way. Its folder picker also grants a folder for
good, but as document links, not paths, so bmlib's `files` module needs the
second file layer LIB §5.1 already names. All-files access would give paths,
but Google Play limits it to certain kinds of app. Its own test and design come
after iOS.

## 9. Order of work

Each step is its own PR, or PRs, with a plan in `docs/superpowers/plans/`:

1. **StudyAnalyzer runs on the iPhone**: the iOS project, and §6, on the app's
   own storage. Ends with the maintainer reading and asking about a paper on
   the phone. Measured here: memory with the web view, MuPDF and the search
   model together, and the hand-off's peak (#70).
2. **bmlib**: the rule of §4.1, in Rust, Python and `bmlib-ffi`.
3. **StudyAnalyzer's library on iOS** (§4).
4. **MedicalFactChecker's library on iOS** (§4): first its library state per
   device, in a PR of its own since the Mac app changes with it; then the
   library (its fetch saves into it, as LIB §5.3 describes for the Mac). Most of
   its library code is built for macOS only today.
5. ***Open in StudyAnalyzer* on iOS** (§5), and receiving the file.

## 10. Checks

Logic is tested as everywhere here: §4.1's rule by a shared fixture, §5's table
by unit tests in MedicalFactChecker, the cleaning of copies in Rust. CI also
checks that the app compiles for iOS. What only a phone can show goes to
`docs/HAND-CHECKS.md`: a key saved and read, the library after a restart and
after an app update, a link and a hand-off file with the app closed and open,
and a run left for a minute.

## 11. Left to the builder

- How the folder picker, the bookmark, the wake lock and the background time
  are reached (Rust through `objc2`, as the Mac's bookmark is, or a small Swift
  plugin). The dialog plugin has no folder picker on iOS.
- What of the generated Xcode project is committed (`.gitignore` leaves out all
  of `src-tauri/gen` today); the signing team stays out of the repository.
- The scene manifest iOS 26 and later require: `~/src/hanzitutor`'s
  `Info.ios.plist` has it, with the reason.
- Where MedicalFactChecker keeps each device's library state (§4.3), and how the
  Mac's is carried over.
- The wording of every message.
