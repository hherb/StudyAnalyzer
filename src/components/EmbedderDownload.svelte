<script lang="ts">
  /**
   * The offer to download the search model, shown when an answer needs passages
   * and the model is missing (or its file is broken): the question, then a
   * progress bar while it downloads. *Cancel* stops the download, or declines it.
   * On mobile data *Download* asks once more first, and *Not now* declines.
   * `downloading`: whether the download is running (bindable, read by the parent).
   * `ondone`: called once the model is downloaded and loaded.
   * `oncancel`: called when the user declines or cancels.
   * `onerror`: called with any failure, already logged.
   */
  import { onMount } from "svelte";
  import * as api from "../lib/api";
  import { afterDownloadPress, embedderPrompt, mobileDataPrompt } from "../lib/interrogator";

  let {
    downloading = $bindable(false),
    ondone,
    oncancel,
    onerror,
  }: {
    downloading?: boolean;
    ondone: () => void;
    oncancel: () => void;
    onerror: (err: api.CommandError) => void;
  } = $props();

  /** The download's size in bytes, once known. */
  let size = $state<number | null>(null);
  /** Whether the second question, asked on mobile data, is showing. */
  let asking = $state(false);
  /** Whether a press on *Download* is reading the network: a second press then does nothing. */
  let reading = $state(false);
  /** The running download's progress; null before its first report. */
  let progress = $state<api.DownloadProgress | null>(null);
  /** Counts downloads started, so a re-sent cancel never reaches a later download than the one it was pressed on. */
  let downloadCount = 0;
  /** Whether the offer was closed (declined, or the screen left): a press still reading the network then downloads nothing. */
  let gone = false;

  /** Logs and reports a failure. */
  function report(where: string, e: unknown) {
    const err = api.toCommandError(e);
    api.logFailure(where, err);
    onerror(err);
  }

  onMount(() => {
    api
      .embedderStatus()
      .then((s) => (size = s.size_bytes))
      .catch((e) => report("embedder status", e));
    return () => {
      gone = true;
    };
  });

  /** *Download*: reads the network again, and on mobile data asks once more instead of downloading. A failure to read it downloads nothing. */
  async function press() {
    if (reading) return;
    reading = true;
    let next: "ask" | "download";
    try {
      const status = await api.embedderStatus();
      size = status.size_bytes;
      next = afterDownloadPress(status.expensive_network);
    } catch (e) {
      return report("embedder status", e);
    } finally {
      reading = false;
    }
    if (gone) return;
    if (next === "ask") asking = true;
    else await download(false);
  }

  /**
   * Downloads and loads the model; a cancel closes the offer, a failure leaves it open to try again.
   * `mobileDataAgreed`: the user said yes to mobile data; without it the download stops itself there.
   */
  async function download(mobileDataAgreed: boolean) {
    asking = false;
    downloading = true;
    downloadCount++;
    progress = null;
    // `downloading` is cleared before the callbacks: they may close this offer.
    try {
      await api.downloadEmbedder((p) => (progress = p), mobileDataAgreed);
      downloading = false;
      ondone();
    } catch (e) {
      downloading = false;
      if (api.toCommandError(e).kind === "cancelled") oncancel();
      else report("embedder download", e);
    }
  }

  /** Cancels a running download (it then rejects as cancelled), or declines the offer. */
  async function cancel() {
    if (!downloading) return oncancel();
    try {
      const run = downloadCount;
      await api.stopWhilePending(api.cancelDownload, () => downloading && downloadCount === run);
    } catch (e) {
      report("cancel download", e);
    }
  }
</script>

<div class="offer" role="status">
  <span>{asking ? mobileDataPrompt(size) : embedderPrompt(size)}</span>
  {#if downloading}
    <progress max={progress?.total || undefined} value={progress?.done} aria-label="Search model download"></progress>
    {#if progress?.total}<span>{Math.floor((progress.done / progress.total) * 100)} %</span>{/if}
    <button onclick={cancel}>Cancel</button>
  {:else if asking}
    <button class="primary" onclick={() => download(true)}>Download on mobile data</button>
    <button onclick={() => oncancel()}>Not now</button>
  {:else}
    <button class="primary" disabled={reading} onclick={press}>Download</button>
    <button onclick={cancel}>Cancel</button>
  {/if}
</div>

<style>
  .offer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    background: var(--warn-bg);
    padding: 0.5rem 1rem;
    font-family: var(--sans);
    font-size: 0.9rem;
  }
  progress {
    flex: 1;
    min-width: 8rem;
  }
</style>
