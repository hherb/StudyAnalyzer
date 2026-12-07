<script lang="ts">
  /**
   * The reviewers of this install: a row each (name, expertise, *appraising
   * now* or *Choose*; while the tab asks, the current reviewer is offered
   * *Choose* too, to confirm themselves), and below them a form to add one. In
   * the Evidence tab (`edit` false) a choice, or an add, makes that reviewer
   * the one appraising; in Settings (`edit` true) each row's name and
   * expertise can be changed and saved, and an add only adds (the first
   * reviewer ever still becomes current). A choice, and the tab's add,
   * first waits for every appraisal write still going
   * (`appraisalWritesSettled`), so a note flushed as the tab unmounted is
   * stored for its own reviewer. Every command returns the new view, passed
   * to `onchange`; a refused one (a blank, too long or taken name; the
   * machine still assessing) comes back as the error, shown by the host, and
   * nothing the reader typed is shortened or dropped.
   * `view`: the reviewers as Rust reads them.
   * `edit`: whether each row can be edited and saved.
   * `busy`: the host's other work, which disables every button but *Cancel*.
   * `onchange`: called with the view after every command that returned one.
   * `onerror`: called with each failure to show, already logged.
   * `oncancel`: when given (the tab's *Switch*), a *Cancel* button; the host closes the prompt.
   */
  import * as api from "../lib/api";
  import { appraisalWritesSettled } from "../lib/appraisalTab.svelte";
  import {
    EXPERTISE_LEVELS,
    EXPORT_LABELS,
    REVIEWER_LABELS,
    appraisingNow,
    expertiseLabel,
    renameWithdrewConsent,
  } from "../lib/reviewers";

  let {
    view,
    edit,
    busy,
    onchange,
    onerror,
    oncancel,
  }: {
    view: api.ReviewersView;
    edit: boolean;
    busy: boolean;
    onchange: (v: api.ReviewersView) => void;
    onerror: (err: api.CommandError) => void;
    oncancel?: () => void;
  } = $props();

  /** Whether one of this component's commands runs. */
  let calling = $state(false);
  /** The add form's name. */
  let newName = $state("");
  /** The add form's expertise. */
  let newExpertise = $state(EXPERTISE_LEVELS[0]);
  /** What the reader typed in a row (Settings), by reviewer id; a row not here shows what is stored. */
  let drafts = $state<Record<number, { name: string; expertise: string }>>({});
  /** Set when the last save withdrew that reviewer's consent (a rename, #179), so it is not gone unsaid. */
  let withdrewNote = $state(false);

  /** What row `r` shows: the reader's edit, else what is stored. */
  function draftOf(r: api.Reviewer) {
    return drafts[r.id] ?? { name: r.name, expertise: r.expertise };
  }

  /** The expertise menu's levels for a row: ours, plus `stored` when it is none of them. */
  function levelsFor(stored: string): string[] {
    return EXPERTISE_LEVELS.includes(stored) ? EXPERTISE_LEVELS : [...EXPERTISE_LEVELS, stored];
  }

  /**
   * Runs one command: shows what it returned through `onchange`, or logs and shows its failure. Returns the view
   * it returned, or null when it failed.
   */
  async function run(where: string, fn: () => Promise<api.ReviewersView>): Promise<api.ReviewersView | null> {
    calling = true;
    withdrewNote = false;
    try {
      const v = await fn();
      onchange(v);
      return v;
    } catch (e) {
      const err = api.toCommandError(e);
      console.error(where, err);
      api.logFailure(where, err);
      onerror(err);
      return null;
    } finally {
      calling = false;
    }
  }

  /** Adds the reviewer typed; the tab's add also chooses them. The form is cleared once it is stored. */
  async function add() {
    const [name, expertise] = [newName, newExpertise];
    const send = async () => {
      // The tab's add chooses them, so it waits like *Choose* (#177).
      if (!edit) await appraisalWritesSettled();
      return api.addReviewer(name, expertise, !edit);
    };
    if (await run("add reviewer", send)) {
      newName = "";
      newExpertise = EXPERTISE_LEVELS[0];
    }
  }

  /** Saves row `r`'s edit; the row shows what is stored again once it is, and says so if it withdrew their consent. */
  async function save(r: api.Reviewer) {
    const d = draftOf(r);
    const v = await run("update reviewer", () => api.updateReviewer(r.id, d.name, d.expertise));
    if (v === null) return;
    delete drafts[r.id];
    withdrewNote = renameWithdrewConsent(r, v);
  }

  /** Whether row `r` differs from what is stored. */
  function changed(r: api.Reviewer): boolean {
    const d = draftOf(r);
    return d.name !== r.name || d.expertise !== r.expertise;
  }
</script>

{#if view.reviewers.length > 0}
  <ul class="reviewers">
    {#each view.reviewers as r (r.id)}
      <li>
        {#if edit}
          <label for="reviewer-name-{r.id}">{REVIEWER_LABELS.name}</label>
          <input
            id="reviewer-name-{r.id}"
            value={draftOf(r).name}
            oninput={(e) => (drafts[r.id] = { ...draftOf(r), name: e.currentTarget.value })}
          />
          <label for="reviewer-expertise-{r.id}">{REVIEWER_LABELS.expertise}</label>
          <select
            id="reviewer-expertise-{r.id}"
            value={draftOf(r).expertise}
            onchange={(e) => (drafts[r.id] = { ...draftOf(r), expertise: e.currentTarget.value })}
          >
            {#each levelsFor(r.expertise) as level}<option value={level}>{expertiseLabel(level)}</option>{/each}
          </select>
          <button type="button" disabled={busy || calling || !changed(r)} onclick={() => save(r)}>
            {REVIEWER_LABELS.save}
          </button>
          <label class="blind">
            <input
              type="checkbox"
              checked={r.blind}
              disabled={busy || calling}
              onchange={async (e) => {
                const target = e.currentTarget;
                // A failed write leaves the view as it was, so nothing re-renders the box: put it back by hand.
                if ((await run("set reviewer blinding", () => api.setReviewerBlinding(r.id, target.checked))) === null)
                  target.checked = r.blind;
              }}
            />
            {REVIEWER_LABELS.blind}
          </label>
          <p class="muted blind-help">{REVIEWER_LABELS.blindHelp}</p>
        {:else}
          <span class="name">{r.name}</span>
          <span class="muted">{expertiseLabel(r.expertise)}</span>
        {/if}
        {#if appraisingNow(view, r)}
          <span class="muted">{REVIEWER_LABELS.current}</span>
        {:else}
          <button
            type="button"
            disabled={busy || calling}
            onclick={() =>
              run("choose reviewer", async () => {
                // A note flushed as the Evidence tab unmounted is stored for the reviewer it was typed by (#177).
                await appraisalWritesSettled();
                return api.chooseReviewer(r.id);
              })}
          >
            {REVIEWER_LABELS.choose}
          </button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}
{#if withdrewNote}<p class="muted" role="status">{EXPORT_LABELS.renameWithdrew}</p>{/if}
<form
  class="add"
  onsubmit={(e) => {
    e.preventDefault();
    add();
  }}
>
  <label for="reviewer-new-name">{REVIEWER_LABELS.name}</label>
  <input id="reviewer-new-name" autocomplete="off" bind:value={newName} />
  <label for="reviewer-new-expertise">{REVIEWER_LABELS.expertise}</label>
  <select id="reviewer-new-expertise" bind:value={newExpertise}>
    {#each EXPERTISE_LEVELS as level}<option value={level}>{expertiseLabel(level)}</option>{/each}
  </select>
  <button class="primary" disabled={busy || calling}>{REVIEWER_LABELS.add}</button>
  {#if oncancel}<button type="button" disabled={calling} onclick={oncancel}>{REVIEWER_LABELS.cancel}</button>{/if}
</form>

<style>
  .reviewers {
    list-style: none;
    margin: 0 0 0.75rem;
    padding: 0;
  }
  li,
  .add {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    padding: 0.35rem 0;
    font-family: var(--sans);
  }
  li {
    border-bottom: 1px solid var(--rule);
  }
  .name {
    font-weight: 600;
  }
  .muted {
    color: var(--muted, inherit);
    opacity: 0.8;
  }
  input,
  select {
    font: 1rem var(--sans);
    padding: 0.4rem;
    min-width: 0;
    background: transparent;
    color: var(--ink);
    border: 1px solid var(--rule);
    border-radius: 4px;
  }
</style>
