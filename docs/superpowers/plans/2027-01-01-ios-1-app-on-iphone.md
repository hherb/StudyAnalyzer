# iOS 1: StudyAnalyzer on the iPhone, implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development or superpowers:executing-plans to
> implement this plan task-by-task, test first. Steps use checkbox (`- [ ]`)
> syntax for tracking.

**Goal:** StudyAnalyzer runs on the maintainer's iPhone, on its own storage:
open a paper, ask about it, get its PICO, see each citation in the paper.

**Architecture:** the same Tauri app, built for iOS from a committed Xcode
project. What iOS needs beyond that sits in one module, `src-tauri/src/phone.rs`
(plain logic, tested on the Mac), over `src-tauri/src/phone/ios.rs` (the calls
into iOS, compiled only there). Everything else is a small change where the
code already is.

**Tech stack:** Tauri 2, Svelte 5, Rust; `objc2` 0.6, `objc2-foundation` 0.3,
`objc2-ui-kit` 0.3 and `block2` 0.6 (all in `Cargo.lock` already) for iOS only.

**Spec:** `docs/superpowers/specs/2027-01-01-ios-design.md`, §6, §9 step 1, §10
and §11 (section numbers below are its), and §5's *No copies left behind*.

**Not in this plan** (§9 steps 2 to 5): the library folder, any change to
MedicalFactChecker or bmlib, `studyanalyzer://` links on iOS.

## Global constraints

- CLAUDE.md's gates and coding rules. No new crate that is not in `Cargo.lock`.
- iOS **17.0** or later, one app for iPhone and iPad; below **700 px** the
  *Chat | Paper* switch, as now.
- The desktop app behaves as before, except that it also names interrupted
  work at launch (Task 7), draws the *Original* tab page by page (Task 3) and
  reloads a page macOS has ended (Task 2).
- The signing team stays out of the repository, and so does the phone's id.
- iOS-only code is chosen by `cfg(target_os = "ios")`; whatever decides
  something is a plain function that takes its facts as arguments, so the Mac's
  tests reach it.

## Review focus

Cases the design does not name, most likely first. Each has its test in the
task given.

1. **The app is started by opening a file.** iOS delivers the copy before or
   while the app starts; the cleaning at launch must not delete it (Task 8).
2. **Two things run at once** and one ends: the screen must stay on for the
   other (Task 5).
3. **Scrolling fast through a 300-page PDF**: drawings no longer needed are
   cancelled, without an error banner (Task 3).
4. **iOS ends only the web page while an answer is being written**: the page
   loads again and does not call the running answer interrupted (Tasks 2, 7).
5. **The page is zoomed by pinching**: the app must not shrink as if a keyboard
   had opened (Task 2).

## The builder's calls (§11)

- **Into iOS through `objc2`**, as the Mac's bookmark is, not a Swift plugin.
  `objc2-network` is an empty placeholder on crates.io, so Network.framework's
  five C functions are declared by hand.
- **The whole generated project is committed** (`src-tauri/gen/apple`), without
  build outputs, as in hanzitutor.
- **Signing uses Xcode's own wildcard profile** on this Mac, as the two test
  apps did, so nothing changes in the maintainer's Apple developer account. If
  Xcode wants to register the app there, stop and ask first.
- **Mobile data unknown counts as mobile data**: if iOS has not said within two
  seconds, the app asks or waits, rather than spend the user's data.
- **The search model's download cannot resume** (bmlib starts it again). On a
  phone its prompt therefore asks to keep the app open; resuming is a bmlib
  issue, filed in Task 9.

---

### Task 1: The iOS project, and CI compiling for iOS

**Files:** create `src-tauri/Info.ios.plist`, `src-tauri/gen/apple/**` (by
`tauri ios init`), `src-tauri/gen/apple/Signing.xcconfig.example`; modify
`src-tauri/tauri.conf.json`, `.gitignore`, `.github/workflows/ci.yml`,
`CLAUDE.md` (*Gates*), `README.md` (*Building from source*).

**Produces:** `pnpm tauri ios build` makes an installable app; the iOS gate
every later task runs:

```sh
IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo clippy -p studyanalyzer-core -p studyanalyzer \
  --all-targets --target aarch64-apple-ios -- -D warnings
```

- [ ] Add `"iOS": { "minimumSystemVersion": "17.0" }` to `bundle` in
  `tauri.conf.json`. Create `Info.ios.plist` with `UIApplicationSceneManifest`
  (`UIApplicationSupportsMultipleScenes` **false**: one window; tao 0.36+ goes
  by the manifest being there), a comment giving hanzitutor's reason (iOS 26+
  kills an app without it), and `LSSupportsOpeningDocumentsInPlace` false.
- [ ] Narrow `.gitignore` from `src-tauri/gen/` to `src-tauri/gen/schemas/` and
  `src-tauri/gen/android/`. Run `pnpm exec tauri ios init --ci`. Give
  `gen/apple/.gitignore` the entries `xcuserdata/`, `build/`, `Externals/`,
  `Signing.xcconfig`. In `project.yml` point `configFiles` (debug and release)
  at `Signing.xcconfig`, exclude `**/libapp.a` from `Externals`, and set the
  deployment target to 17.0; regenerate with `xcodegen generate`. The example
  file holds `DEVELOPMENT_TEAM = YOUR_TEAM_ID` and `CODE_SIGN_STYLE = Automatic`.
- [ ] Check what would be committed: `git add -n src-tauri/gen/apple` lists no
  build output, and a search of it for the team id and the phone's id finds
  nothing.
- [ ] Build for the simulator and start it there:
  `pnpm exec tauri ios build --debug --target aarch64-sim`, then
  `xcrun simctl install` and `launch` on an **iOS 26 or later** simulator.
  Expected: the start screen shows, in a screenshot; the built `Info.plist` has
  the scene manifest and `MinimumOSVersion` 17.0.
- [ ] Run the iOS gate above. Expected: exit 0, no warning.
- [ ] Add it to CI as the step *Lint the Rust for iOS* (with
  `targets: aarch64-apple-ios` on the toolchain step), to CLAUDE.md's gates and
  to README, with the build and install commands
  (`xcrun devicectl device install app --device <id> <app>`).
- [ ] Commit: `feat: an iOS project, and CI compiles for iOS`.

### Task 2: The screen on a phone

**Files:** create `src/lib/viewport.ts`, `src/lib/viewport.test.ts`; modify
`src/main.ts`, `src/app.css`, `src/App.svelte` (`.topbar`, `main`),
`src/components/{StartScreen,Settings}.svelte`, `src-tauri/src/lib.rs`.

**Produces:** `appHeight(visual: { height: number; scale: number }): number`
(whole CSS pixels) and `followViewport(w: Window): void`, which sets
`--app-height` on the document element at each `visualViewport` resize and
scrolls the window back to its top.

- [ ] Failing tests in `viewport.test.ts`:

```ts
test("the keyboard takes its height off the app", () =>
  expect(appHeight({ height: 490.4, scale: 1 })).toBe(490));
test("pinching in does not shrink the app", () =>
  expect(appHeight({ height: 420, scale: 2 })).toBe(840));
```

- [ ] Implement, call `followViewport(window)` in `main.ts` (nothing happens
  without `visualViewport`), and use `height: var(--app-height, 100dvh)` in
  `#app.fill`.
- [ ] Safe areas: the top bar pads by `env(safe-area-inset-top)` and the left
  and right insets, the page's foot by `env(safe-area-inset-bottom)`, each
  added to today's padding.
- [ ] The line about dropping a file is hidden where the main pointer is a
  finger (`@media (hover: none) and (pointer: coarse)`).
- [ ] `autocapitalize="off" autocorrect="off" spellcheck="false"` on the
  identifier, model, API key and email boxes: iOS would otherwise change a DOI
  or a key as it is typed.
- [ ] `tauri::Builder::on_web_content_process_terminate`: log a warning and
  `reload()` the webview (log an error if that fails). iOS, short of memory, can
  end the web page's process alone, which leaves a white screen.
- [ ] See it in the simulator: home bar and notch clear, keyboard open over the
  question box, portrait and landscape, light and dark. End the page's process
  (`com.apple.WebKit.WebContent` of that simulator, by its process id): the
  start screen comes back.
- [ ] Gates; commit: `feat: the screen fits a phone`.

### Task 3: The *Original* tab draws only the pages near the view

Today every page is drawn and kept: about 8.5 MB each on the maintainer's
phone, so a long PDF runs out of memory there.

**Files:** create `src/lib/pdfPages.ts`, `src/lib/pdfPages.test.ts`; modify
`src/components/OriginalPdf.svelte`.

**Produces:**

```ts
/** One page being drawn. `done` rejects when `cancel` stops it. */
export interface PageDraw { done: Promise<void>; cancel(): void }
export interface PageKeeper { show(n: number): void; hide(n: number): void; close(): void }
export function pageKeeper(
  draw: (n: number) => PageDraw,
  release: (n: number) => void,
  onfail: (n: number, e: unknown) => void,
): PageKeeper;
```

- [ ] Failing tests with a fake `draw`: `show` twice draws once; `hide` after
  `done` releases once; `hide` before `done` cancels, releases, and **does not
  call `onfail`**; `show` after `hide` draws again; a real failure reaches
  `onfail` once with its page; `close` cancels and releases every page, and a
  late rejection is silent; showing and hiding 300 pages in turn leaves only
  the last one drawn.
- [ ] Implement. In the component each page gets a placeholder of its final
  size, so the scroll position never jumps; an `IntersectionObserver` with a
  margin of one screen above and below (a named constant) calls `show` and
  `hide`. `release` sets the canvas's width and height to 0 before removing it
  (WebKit keeps the memory otherwise). `aria-label` *Page n of N* moves to the
  placeholder.
- [ ] Look at it on the Mac with a long PDF: pages appear while scrolling, and
  a jump to the end works.
- [ ] Gates; commit: `fix: the Original tab keeps only the pages near the view`.

### Task 4: A phone's models

**Files:** modify `crates/studyanalyzer-core/src/{config,llm_settings}.rs`.

**Produces:** `config::EMBEDDING_MODEL` is `ARCTIC_EMBED_L_V2_Q8_0` on iOS and
Android, `…_F16` elsewhere; `config::LOCAL_MODELS: bool` (false on both);
`llm_settings::offered(spec: &ProviderSpec, local_models: bool) -> bool`.

- [ ] Failing tests: `offered` is false only for a provider with `is_local` where
  local models are not; with them off, the list `llm_settings` builds has every
  hosted provider and neither `ollama` nor `omlx`; choosing `ollama:m` is
  refused, and so is making a client for an `ollama:m` chosen earlier. Both
  messages say: *ollama runs on the same computer as the app, which a phone or
  tablet cannot do. Choose another provider in Settings.*
- [ ] Implement with inner functions that take `local_models`; the public ones
  pass `LOCAL_MODELS`, so no caller changes. README and two doc comments name
  1.1 GB: add that it is 0.6 GB on a phone.
- [ ] Gates and the iOS gate; commit: `feat: phones get Q8_0 and hosted models`.

### Task 5: Awake during a run, and giving memory back

**Files:** create `src-tauri/src/phone.rs`, `src-tauri/src/phone/ios.rs`; modify
`src-tauri/src/commands.rs` (`blocking`), `src-tauri/src/lib.rs` (setup, window
events), `src-tauri/Cargo.toml`,
`crates/studyanalyzer-core/src/embedder.rs`.

**Produces:**

```rust
/// Counts the work that must not be cut off.
pub struct Awake(AtomicUsize);
impl Awake {
    pub fn enter(&self) -> bool;    // true when this is the first
    pub fn leave(&self) -> bool;    // true when this was the last
    pub fn working(&self) -> bool;
}
/// Keeps the device awake until dropped; does nothing off iOS.
pub fn keep_awake<R: Runtime>(app: &AppHandle<R>) -> AwakeGuard<R>;
/// Starts what iOS reports by itself: memory warnings (Task 6 adds the network).
pub fn start<R: Runtime>(app: &AppHandle<R>);
/// The app left the front, or came back to it.
pub fn focus_changed<R: Runtime>(app: &AppHandle<R>, focused: bool);
// core, ModelSlot<E>:
/// Unloads the model unless it is in use; true when one was unloaded.
pub fn unload_if_idle(&self) -> bool;
```

- [ ] Failing tests: of two pieces of work, the first to end leaves `working()`
  true and `leave` false, the second true; a guard dropped by a panic leaves the
  count at 0. `unload_if_idle` is false, and returns at once, while another
  thread is embedding; true when idle, after which `is_loaded()` is false and
  the next need loads it again; false with nothing loaded.
- [ ] Implement. `blocking` takes the guard before it queues the work and moves
  it in, so every command is covered in one place.
  - On a change, the closure sent to the main thread reads `working()` **then**
    and sets `UIApplication.isIdleTimerDisabled` by it: two changes may arrive
    in the other order.
  - `focus_changed(false)` with work running asks for a background task;
    coming back, the work ending, or iOS's expiry call ends it, once.
  - The memory warning's observer hands `unload_if_idle` to a thread of its own.
    Each of these is a log line.
  - At setup, on iOS: make the models folder if missing and mark it
    `NSURLIsExcludedFromBackupKey`; a failure is logged, not fatal.
- [ ] See it in the simulator: *Debug → Simulate Memory Warning* writes the log
  line; starting a run and going to the home screen logs the background task's
  start and end.
- [ ] Gates and the iOS gate; commit:
  `feat: a run keeps the phone awake, and a memory warning unloads the model`.

### Task 6: Mobile data

**Files:** modify `src-tauri/src/{phone,phone/ios,commands,contract}.rs`,
`src-tauri/src/{overview_commands,retraction_commands}.rs`, core's
`retraction_watch.rs`, `src/lib/{api,interrogator}.ts`, their tests, the
contract fixture, `src/components/EmbedderDownload.svelte`.

**Consumes:** `phone::start` (Task 5). **Produces:**

```rust
/// What the network costs, once iOS has said.
pub struct NetworkCost { /* Mutex<Option<bool>>, Condvar */ }
impl NetworkCost {
    pub fn set(&self, expensive: bool);
    pub fn expensive(&self, wait: Duration) -> bool;   // unknown after `wait`: true
}
/// False off iOS; otherwise waits at most NETWORK_ANSWER_WAIT (2 s). Not for the main thread.
pub fn network_is_expensive() -> bool;
```

`EmbedderStatus` gains `expensive_network: bool`; core's `refresh` gains
`hold: bool` after `email`, and `Refreshed` gains `held: bool`;
`RetractionSlot` gains `waits_on_network: AtomicBool`, and `wants_refresh` an
`expensive: bool` after `email_set`. In TypeScript:
`mobileDataPrompt(sizeBytes: number | null): string`.

- [ ] Failing tests:
  - `NetworkCost`: a value set answers at once; the latest value wins; unknown
    is `true` after the wait.
  - `refresh` with `hold`: a fresh copy is used as ever; a stale one is loaded
    and its problem reads *the copy from ‹date› is out of date; a new one is
    downloaded once this device is off mobile data*; with no copy nothing is
    requested and `held` is true, `error` none. No email still reads as no
    email.
  - `refresh_with`: held with no copy leaves the index
    `Unusable("waiting for a network other than mobile data")`.
  - `wants_refresh`: a held slot is not due while `expensive`, and is due the
    moment it is not, whatever `retry_at` says. Without this the Overview would
    start the refresh over at each of its own events.
  - `mobileDataPrompt(634_554_720)` is *This device is on mobile data. Download
    0.6 GB now? Keep StudyAnalyzer open until it is done.*
- [ ] Implement: `NWPathMonitor` on a queue of its own sets `NetworkCost`.
  *Download* reads `embedder_status` again at the press; on an expensive network
  it shows the prompt with *Download on mobile data* and *Not now*, and only the
  first of these downloads.
- [ ] Gates and the iOS gate; commit:
  `feat: large downloads ask, or wait, on mobile data`.

### Task 7: Naming what was interrupted

An answer is stored only when it ends, and PICO stores nothing until it is
done. If the app is ended while one runs, both vanish without a word.

**Files:** create `crates/studyanalyzer-core/src/running_work.rs`,
`src/lib/interrupted.ts`, `src/lib/interrupted.test.ts`; modify core's `lib.rs`
and `config.rs` (two setting keys), `src-tauri/src/{commands,contract,lib,state}.rs`,
`src/lib/api.ts`, the contract fixture and test, `src/App.svelte`.

**Produces:**

```rust
pub enum Work { Answer { paper_id: String, question: String }, Pico { paper_id: String } }
pub enum WorkKind { Answer, Pico }                     // served as "answer", "pico"
pub struct Interrupted { pub kind: WorkKind, pub paper_id: String, pub title: String,
                         pub question: Option<String> }
pub fn began(db: &mut dyn Db, work: &Work) -> Result<(), StoreError>;
pub fn ended(db: &mut dyn Db, work: &Work) -> Result<(), StoreError>;
pub fn interrupted(db: &mut dyn Db) -> Result<Vec<Interrupted>, StoreError>;  // reads and clears
```

Command `take_interrupted() -> Vec<Interrupted>`. In TypeScript:
`interruptedLine(i: Interrupted): string` and
`questionOnOpen(opened: string, shown: string | undefined, typed: string, kept: ReadonlyMap<string, string>): string`.

- [ ] Failing tests, core: `began` then `interrupted` gives the work with its
  paper's title, and a second call nothing; after `ended`, nothing; `ended` for
  an older answer does not remove a newer one's row; an answer and a PICO run
  are both named; a row that cannot be read is removed, logged, and does not
  hide the other; a paper no longer stored is left out.
- [ ] Failing tests, commands: a failed ask and a stopped one leave nothing to
  name; `take_interrupted` gives the list **once**, and an answer running at the
  second call is not in it (the page reloaded by Task 2).
- [ ] Failing tests, webview: `questionOnOpen` keeps what is typed when the same
  paper opens again, gives the kept question when its paper opens, else `""`.
  The lines: *StudyAnalyzer was closed while it was answering a question about
  “‹title›”. Open the paper to ask it again: the question is in its box.* and
  *… while it was extracting the PICO of “‹title›”. Open the paper to start it
  again.*
- [ ] Implement: `ask_with` and `run_pico_with` call `began` once their checks
  have passed and `ended` whatever the result (a failing `ended` is logged).
  `setup_state` reads the list into `AppState.interrupted`, before any command.
  `App.svelte` shows each line as it shows a hand-off's notice, and `land` sets
  the question by `questionOnOpen`.
- [ ] Gates; commit: `feat: the next launch names an interrupted answer or PICO`.

### Task 8: No copies left behind

iOS copies a picked or opened file into the app and never removes the copy.

**Files:** create `src-tauri/src/copies.rs`; modify
`src-tauri/src/{commands,handoff,lib}.rs`, core's `config.rs`.

**Produces:**

```rust
/// Where iOS puts such copies: `Documents/Inbox` and `tmp/<identifier>-Inbox`
/// under `home`. Empty off iOS, where a chosen file is the user's own.
pub fn inboxes(home: &Path, identifier: &str) -> Vec<PathBuf>;
/// Deletes `path` if it is really inside one of `inboxes`; true when deleted.
pub fn delete_copy(path: &Path, inboxes: &[PathBuf]) -> bool;
/// Deletes what an earlier launch left in `inboxes`: files older than `max_age`.
pub fn clear_left_over(inboxes: &[PathBuf], max_age: Duration);
```

- [ ] Failing tests, in temporary folders: a file in an inbox is deleted; one
  beside it, one reached by `..`, and one outside that a **symlink** in the
  inbox names are not (compare canonical paths); no inboxes deletes nothing;
  `clear_left_over` **keeps a file that has just arrived**, deletes one past the
  age, and is harmless on a missing folder. On a Mac `inboxes` is empty.
- [ ] Implement. The age is `LEFT_OVER_COPY_AGE` (one hour) since the inode's
  change time (`MetadataExt::ctime`): a copy keeps its original's modification
  date. `open_file` and `attach_file` delete the copy when they return, also on
  a failure (its grant is spent); `receive_file` once the hand-off is stored,
  and otherwise leaves it to the next launch. `setup_state` clears beside
  `clear_scratch`. Each deletion that fails is logged.
- [ ] Gates and the iOS gate; commit: `feat: files iOS copies in are not kept`.

### Task 9: On the phone

**Files:** modify `docs/{HAND-CHECKS,DECISIONS}.md`, `HANDOVER.md`,
`ROADMAP.md`, `README.md` (*Platforms*), this plan (*Changed while building*).

- [ ] Ask the maintainer before installing. Then build a release build, install
  and start it on the iPhone. Check in the signed app that it carries an
  application identifier (every key call fails without one).
- [ ] With the maintainer: save a model key, close the app, and use it; open a
  paper from Files, by identifier and by paste; ask, and tap a citation; run
  PICO; open a long PDF's *Original* tab.
- [ ] Measure with Instruments (`xcrun xctrace record`, *Activity Monitor*), app
  and web page together: a paper that needs the search model, read from a PDF,
  with the *Original* tab open; and a hand-off near `MAX_HANDOFF_BYTES` (#70).
  Write both peaks into DECISIONS, *Phase 4*, and on #70. If iOS ends the app
  in either, stop and bring the numbers to the maintainer.
- [ ] Add to HAND-CHECKS what is left: a run left for a minute, and for ten;
  the screen staying on in a run; an interrupted answer after the app is swiped
  away; mobile data (the prompt, the Retraction Watch line); a DOI typed with
  `--` in it; rotation, dark mode, an iPad.
- [ ] File the bmlib issue: the model's download starts over after a break.
- [ ] Update DECISIONS, HANDOVER, ROADMAP, README; all gates; commit, push, PR.

## Changed while building

Tasks 1 to 8 are built; Task 9's phone checks are owed
(`docs/HAND-CHECKS.md`). What differs from the plan above:

- **Task 1.** No `Signing.xcconfig`: xcodegen copies a team from it into the
  project file, as Tauri's device build does, so `*.xcodeproj` and the
  generated `Info.plist` are git-ignored instead and the team is given at
  build time. The project links Accelerate (llama.cpp). `tauri ios build`
  refuses the simulator on this Mac (no runtime of Xcode's own SDK version),
  and for a device it may register the app in the developer account, so
  `scripts/ios.sh` builds both, unsigned, and signs a device build with an
  existing profile. A test import needed gating for the iOS lint to pass.
- **Task 2.** The blank strip at the bottom came from the web view's scroll
  view insetting its content; `phone::fill_screen` turns that off, which
  brought `phone.rs` and `phone/ios.rs` forward from Task 5. The page scrolls
  back to the top only in the fill layout at scale 1. Keyboard and rotation
  were not seen (no taps in the simulator without taking over the screen).
- **Task 3.** Seen in a browser over a 300-page PDF, not in the Mac app.
- **Task 5.** The Retraction Watch refresh holds the awake guard too. A model
  unloaded mid-answer is loaded again by the next embedding call. The
  screen-on change is not logged. Leaving the app during a run was not seen
  in the simulator; the memory warning and the backup exclusion were.
- **Task 6.** A held refresh comes before the stored-failure check.
  `NetworkCost::set` says whether the value is news (one log line per change).
  *Not now* declines. Network.framework is linked by the Xcode project.
  Nothing starts the refresh when the network changes by itself.
- **Task 7.** The bracket `recorded` is what the commands' tests exercise (an
  ask reaches the provider before it begins). A kept question is given once.
- **Task 8.** The copy is deleted as soon as it is read. One log line per
  launch names the inboxes.
- **Task 9.** A signed release build is made and checked for its application
  identifier; it is not installed. bmlib #1006 is filed. The measurements and
  the checks with the maintainer are owed.
- **After the whole-branch review.** A download begun off mobile data stops
  itself once the device is on it (`download_embedder` takes the user's yes).
  A page the system reloaded says so, with whether an answer still runs
  (`take_page_reloaded`). Nothing is loaded after the exit's unload. A run
  that panics is taken off the record (Task 7 left its row). *Download* is
  dead while the network is read. `scripts/ios.sh` honours
  `CARGO_TARGET_DIR`. A phone's log lines carry time and level.
