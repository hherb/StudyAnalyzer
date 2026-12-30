// The Agreement screen's reads: who is appraising, then what Rust gives that reviewer. A result that a later read
// has overtaken is never shown: it could be the previous reviewer's report, whose papers the one appraising now was
// not told about and is not marked for (design 2026-12-28, §9).
import * as api from "./api";
import { appraisalWritesSettled } from "./appraisalTab.svelte";

/** What the screen's state needs from its host. */
export interface AgreementScreenOptions {
  /** Called as each read starts, so the host drops the message of one that failed before. */
  onread: () => void;
  /** Shows a failure (already logged). */
  onerror: (err: api.CommandError) => void;
}

/** The Agreement screen's state. */
export class AgreementScreen {
  /** The reviewers, or null until read. */
  reviewers = $state<api.ReviewersView | null>(null);
  /** Whether *Switch* shows the reviewer prompt. */
  choosing = $state(false);
  /** What Rust gave for the reviewer appraising, or null while it is read (or could not be). */
  view = $state<api.AgreementView | null>(null);
  /** Whether a read runs; the first starts as the screen opens. */
  loading = $state(true);
  /** Counts the reads, so only the latest shows its result and ends `loading`. */
  private latest = 0;

  /** The host hooks this state works with. */
  private readonly opts: AgreementScreenOptions;

  /** Builds the state over `opts`. */
  constructor(opts: AgreementScreenOptions) {
    this.opts = opts;
  }

  /** Whether the reader is asked who is appraising: Rust says to, or *Switch* was pressed. */
  get asking(): boolean {
    return this.reviewers !== null && (this.reviewers.ask || this.choosing);
  }

  /** Whether a read failed and left nothing to show. */
  get failed(): boolean {
    return !this.loading && !this.asking && this.view === null;
  }

  /** Runs one read, logging and showing its failure; `show` drops its result when a later read has started. */
  private async read<T>(where: string, get: () => Promise<T>, show: (result: T) => void): Promise<void> {
    const mine = ++this.latest;
    this.loading = true;
    this.opts.onread();
    try {
      const result = await get();
      if (mine === this.latest) show(result);
    } catch (e) {
      const err = api.toCommandError(e);
      console.error(where, err);
      api.logFailure(where, err);
      this.opts.onerror(err);
    } finally {
      if (mine === this.latest) this.loading = false;
    }
  }

  /** Reads who is appraising, then their view. */
  start(): Promise<void> {
    return this.read("reviewers", api.reviewers, (v) => this.chosen(v));
  }

  /** Reads the view of the reviewer appraising; `open` is their *Open* after the notice. */
  load(open: boolean): Promise<void> {
    this.view = null;
    return this.read(
      "agreement",
      async () => {
        // A note still being stored as its tab closed belongs in the report.
        await appraisalWritesSettled();
        return api.agreement(open);
      },
      (v) => (this.view = v),
    );
  }

  /** Takes who is appraising; once that is settled, reads their view from the start. */
  chosen(v: api.ReviewersView): void {
    this.reviewers = v;
    this.choosing = false;
    this.view = null;
    if (!v.ask) void this.load(false);
  }

  /** *Try again* after a failed read. It never opens past the notice. */
  retry(): Promise<void> {
    return this.reviewers ? this.load(false) : this.start();
  }
}
