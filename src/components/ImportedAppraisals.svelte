<script lang="ts">
  /**
   * The appraisal files imported from other reviewers, under Settings'
   * reviewers (agreement design 2026-12-28, §6): a row each, *Import
   * appraisal files…* (Rust shows the dialog, several files at once) with
   * what each chosen file came to, and *Remove* on a row after a
   * confirmation. Imports belong to the install, so nobody needs to be
   * chosen as appraising. The list is read on mount and after each change.
   * `onerror`: called with each failure to show, already logged.
   * `busy`: bound; true while a command runs (Settings then cannot be left,
   *   so what each file came to is not lost with the screen).
   */
  import { onMount } from "svelte";
  import * as api from "../lib/api";
  import { IMPORT_LABELS, importedLine, importNotice, removeImportQuestion } from "../lib/imports";

  let { onerror, busy = $bindable(false) }: { onerror: (err: api.CommandError) => void; busy?: boolean } =
    $props();

  /** The imported files, or null until read (or when the last read failed). */
  let files = $state<api.ImportedFile[] | null>(null);
  /** Whether the last read of the list failed. */
  let unread = $state(false);
  /** What the last import came to, one entry per chosen file; null when there is nothing to say. */
  let outcomes = $state<api.ImportOutcome[] | null>(null);
  /** The file whose removal awaits the reader's answer. */
  let pending = $state<api.ImportedFile | null>(null);
  /** Whether a command of this component runs. */
  let calling = $state(false);
  $effect(() => {
    busy = calling;
  });

  /** Logs a failure and shows it. */
  function report(where: string, e: unknown) {
    const err = api.toCommandError(e);
    console.error(where, err);
    api.logFailure(where, err);
    onerror(err);
  }

  /** Reads the list; on failure the one shown goes, since it may be out of date. */
  async function load() {
    try {
      files = await api.importedAppraisals();
      unread = false;
    } catch (e) {
      files = null;
      unread = true;
      report("imported appraisals", e);
    }
  }

  /** Runs one change, then reads the list again (after a failed one too); a failed change is shown last. */
  async function change(where: string, fn: () => Promise<void>) {
    calling = true;
    outcomes = null;
    let failure: unknown = null;
    try {
      await fn();
    } catch (e) {
      failure = e;
    }
    await load();
    calling = false;
    if (failure !== null) report(where, failure);
  }

  /** Imports the files the reader chooses. */
  const importFiles = () =>
    change("import appraisals", async () => {
      outcomes = await api.importAppraisals();
    });

  /** Removes the file the reader confirmed. */
  function remove(file: api.ImportedFile) {
    pending = null;
    return change("remove imported appraisals", () => api.removeImportedAppraisals(file.id));
  }

  onMount(load);
</script>

<h4>{IMPORT_LABELS.heading}</h4>
<p class="muted">{IMPORT_LABELS.help}</p>
<p>
  <button type="button" disabled={calling || pending !== null} onclick={importFiles}>{IMPORT_LABELS.import}</button>
</p>
{#if outcomes}
  <div role="status">
    {#if outcomes.length === 0}
      <p>{IMPORT_LABELS.cancelled}</p>
    {:else}
      <!-- By place: two chosen files can have one name. A name or reason is a file's own text, so its direction stays inside. -->
      <ul>
        {#each outcomes as o, i (i)}
          <li class:problem={o.status === "not_imported"}><bdi>{o.name}</bdi>: <bdi>{importNotice(o)}</bdi></li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}
{#if pending}
  {@const file = pending}
  <div class="confirm" role="alertdialog" aria-label={IMPORT_LABELS.confirm}>
    <p>{IMPORT_LABELS.removeFile} <bdi>{file.label}</bdi>{removeImportQuestion(file)}</p>
    <button type="button" class="primary" onclick={() => remove(file)}>{IMPORT_LABELS.remove}</button>
    <button type="button" onclick={() => (pending = null)}>{IMPORT_LABELS.keep}</button>
  </div>
{/if}
{#if unread}
  <p class="muted">{IMPORT_LABELS.unread}</p>
{:else if files?.length === 0}
  <p class="muted">{IMPORT_LABELS.none}</p>
{:else if files}
  <ul class="files">
    {#each files as f (f.id)}
      <li>
        <bdi class="name">{f.label}</bdi>
        <span class="muted">{importedLine(f)}</span>
        <button
          type="button"
          aria-label="{IMPORT_LABELS.remove}: {f.label}, {importedLine(f)}"
          disabled={calling || pending !== null}
          onclick={() => {
            outcomes = null;
            pending = f;
          }}>{IMPORT_LABELS.remove}</button
        >
      </li>
    {/each}
  </ul>
{/if}

<style>
  h4 {
    margin: 0.75rem 0 0.25rem;
    font-family: var(--sans);
  }
  p,
  li {
    font-family: var(--sans);
  }
  .files {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
  }
  .files li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.35rem 0;
    border-bottom: 1px solid var(--rule);
  }
  .name {
    font-weight: 600;
  }
  .confirm {
    border: 1px solid currentColor;
    padding: 0.5em 1em;
    margin-block: 0.5em;
  }
  .muted {
    color: var(--muted, inherit);
    opacity: 0.8;
  }
  .problem {
    color: var(--err-ink);
  }
</style>
