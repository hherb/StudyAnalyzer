/**
 * Which pages of a long document are drawn: only those near the view. A
 * drawn page costs memory by its pixels (several megabytes on a phone), so
 * one that is scrolled away is released, and drawn again when it comes back.
 */

/** One page being drawn. `done` rejects when `cancel` stops it. */
export interface PageDraw {
  /** Settles when the drawing ends: resolved when the page is drawn, rejected when it failed or was cancelled. */
  done: Promise<void>;
  /** Stops the drawing. */
  cancel(): void;
}

/** Draws pages as they come near the view and releases them as they leave. */
export interface PageKeeper {
  /** Page `n` is near the view: draws it, unless it is drawn or being drawn. */
  show(n: number): void;
  /** Page `n` has left: stops its drawing if it still runs, and releases it. */
  hide(n: number): void;
  /** The document is closed: stops and releases every page; nothing is drawn after. */
  close(): void;
}

/** A page the keeper holds: its drawing, and whether that has ended well. */
interface Kept {
  drawing: PageDraw;
  drawn: boolean;
}

/**
 * A keeper that starts a page's drawing with `draw`, gives its memory back
 * with `release`, and reports a drawing that failed to `onfail` (with the
 * page; it is released, and drawn again when next shown). A drawing the
 * keeper cancelled itself is not a failure.
 */
export function pageKeeper(
  draw: (n: number) => PageDraw,
  release: (n: number) => void,
  onfail: (n: number, e: unknown) => void,
): PageKeeper {
  const kept = new Map<number, Kept>();
  let closed = false;

  /** Stops `page`'s drawing if it still runs, and releases the page. */
  const drop = (n: number, page: Kept) => {
    if (!page.drawn) page.drawing.cancel();
    release(n);
  };

  return {
    show(n) {
      if (closed || kept.has(n)) return;
      const page: Kept = { drawing: draw(n), drawn: false };
      kept.set(n, page);
      page.drawing.done.then(
        () => (page.drawn = true),
        (e) => {
          // No longer the page's drawing: it was hidden (and cancelled), or the document closed.
          if (kept.get(n) !== page) return;
          kept.delete(n);
          release(n);
          onfail(n, e);
        },
      );
    },
    hide(n) {
      const page = kept.get(n);
      if (!page) return;
      kept.delete(n);
      drop(n, page);
    },
    close() {
      closed = true;
      const all = [...kept];
      kept.clear();
      for (const [n, page] of all) drop(n, page);
    },
  };
}
