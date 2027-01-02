<script lang="ts">
  /**
   * The paper's PDF (the one its text was derived from, or the one kept beside
   * its JATS), drawn with pdf.js, so the parsed text can be checked against it
   * by eye. Every page has its place from the start; only the pages near the
   * view are drawn, and a page scrolled away gives its memory back
   * (`lib/pdfPages`), so a long PDF fits a phone.
   * `paperId`: the paper whose original to show.
   * `onerror`: called with any failure to load or draw it.
   */
  import { onMount } from "svelte";
  import type { PDFPageProxy } from "pdfjs-dist";
  import * as api from "../lib/api";
  import { pageKeeper, type PageDraw } from "../lib/pdfPages";

  /** The widest a page is drawn, in CSS pixels; narrower windows draw it narrower. */
  const MAX_PAGE_WIDTH = 900;
  /** How far above and below the view a page is already drawn: one height of the view (an `IntersectionObserver` margin). */
  const DRAW_AHEAD = "100% 0px";

  let { paperId, onerror }: { paperId: string; onerror: (err: api.CommandError) => void } = $props();
  let pages: HTMLDivElement;
  let loading = $state(true);

  /** The nearest ancestor of `el` that scrolls, or null when the window does. */
  function scroller(el: HTMLElement): HTMLElement | null {
    for (let up = el.parentElement; up; up = up.parentElement) {
      if (/auto|scroll/.test(getComputedStyle(up).overflowY)) return up;
    }
    return null;
  }

  onMount(() => {
    let closed = false;
    let close: (() => void) | undefined;
    /** Reports a failure to load or draw, unless the tab was left (destroying the document rejects what runs). */
    const fail = (e: unknown) => {
      if (closed) return;
      const err = api.toCommandError(e);
      api.logFailure("original PDF", err);
      onerror({ ...err, message: `The original PDF could not be shown: ${err.message}` });
    };
    (async () => {
      // Loaded here, not at startup: pdf.js is large and only this tab needs it.
      const [pdfjs, worker, bytes] = await Promise.all([
        import("pdfjs-dist"),
        import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
        api.originalPdf(paperId),
      ]);
      pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
      const task = pdfjs.getDocument({ data: new Uint8Array(bytes) });
      close = () => void task.destroy();
      const doc = await task.promise;
      // The room between the paddings: a page drawn wider than it is shown would cost memory for nothing.
      const around = getComputedStyle(pages);
      const room = pages.clientWidth - parseFloat(around.paddingLeft) - parseFloat(around.paddingRight);
      const width = Math.min(room, MAX_PAGE_WIDTH);
      /** Each page and the element that keeps its place, by page number. */
      const sheets = new Map<number, { page: PDFPageProxy; holder: HTMLDivElement }>();

      /** Draws page `n` on a new canvas in its place, at the screen's pixel density so text stays sharp. */
      const draw = (n: number): PageDraw => {
        try {
          const { page, holder } = sheets.get(n)!;
          const scale = width / page.getViewport({ scale: 1 }).width;
          const viewport = page.getViewport({ scale: scale * window.devicePixelRatio });
          const canvas = document.createElement("canvas");
          canvas.width = viewport.width;
          canvas.height = viewport.height;
          holder.replaceChildren(canvas);
          const render = page.render({ canvas, viewport });
          return { done: render.promise, cancel: () => render.cancel() };
        } catch (e) {
          return { done: Promise.reject(e), cancel: () => {} };
        }
      };
      /** Gives back page `n`'s pixels and what pdf.js kept to draw it. */
      const release = (n: number) => {
        const { page, holder } = sheets.get(n)!;
        const canvas = holder.querySelector("canvas");
        if (canvas) {
          // WebKit frees a canvas's memory only once it has no pixels.
          canvas.width = 0;
          canvas.height = 0;
          canvas.remove();
        }
        page.cleanup();
      };
      const keeper = pageKeeper(draw, release, (_n, e) => fail(e));
      const watcher = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            const n = Number((entry.target as HTMLElement).dataset.page);
            if (entry.isIntersecting) keeper.show(n);
            else keeper.hide(n);
          }
        },
        { root: scroller(pages), rootMargin: DRAW_AHEAD },
      );
      close = () => {
        watcher.disconnect();
        keeper.close();
        void task.destroy();
      };
      if (closed) return close();
      for (let n = 1; n <= doc.numPages && !closed; n++) {
        const page = await doc.getPage(n);
        const natural = page.getViewport({ scale: 1 });
        // The page's place, at its final size from the start, so nothing jumps as pages are drawn.
        const holder = document.createElement("div");
        holder.className = "page";
        holder.dataset.page = String(n);
        holder.setAttribute("role", "img");
        holder.setAttribute("aria-label", `Page ${n} of ${doc.numPages}`);
        holder.style.width = `${width}px`;
        holder.style.aspectRatio = `${natural.width} / ${natural.height}`;
        sheets.set(n, { page, holder });
        pages.append(holder);
        watcher.observe(holder);
        loading = false;
      }
    })()
      .catch(fail)
      .finally(() => (loading = false));
    return () => {
      closed = true;
      close?.();
    };
  });
</script>

{#if loading}<p class="loading">Loading the original…</p>{/if}
<div class="pages" bind:this={pages}></div>

<style>
  .pages {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1rem;
    padding: 1rem;
  }
  /* A page's place: a blank sheet until the page is drawn. */
  .pages :global(.page) {
    max-width: 100%;
    background: #fff;
    box-shadow: 0 1px 4px rgb(0 0 0 / 0.25);
  }
  .pages :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .loading {
    text-align: center;
    font-family: var(--sans);
  }
</style>
