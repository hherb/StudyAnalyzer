<script lang="ts">
  /**
   * One table of the Agreement screen (design 2026-12-28, §8): a pair of
   * raters, or several pairs added up, with a row per item. Each percentage
   * stands beside its counts. A row's button opens the item's counts, value by
   * value, with what the figures leave unsaid (`rowNotes`).
   * `group`: the table; `items`: the report's items, for wording and values;
   * `names`: every rater's name (`raterNames`).
   */
  import type { AgreementGroup, AgreementItem } from "../lib/api";
  import {
    AGREEMENT_LABELS,
    groupTitle,
    itemLabel,
    percent,
    rowNotes,
    sideNames,
    valueLabel,
  } from "../lib/agreement";

  let { group, items, names }: { group: AgreementGroup; items: AgreementItem[]; names: string[] } = $props();

  let sides = $derived(sideNames(group, names));
  /** The items whose counts are open. */
  let open = $state<Record<string, boolean>>({});
  /** The columns, for a row that spans them. */
  let columns = $derived(group.directed ? 6 : 4);
</script>

<section>
  <h3><bdi>{groupTitle(group, names)}</bdi></h3>
  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th scope="col">{AGREEMENT_LABELS.item}</th>
          <th scope="col" class="n">{AGREEMENT_LABELS.papers}</th>
          <th scope="col" class="n">{AGREEMENT_LABELS.compared}</th>
          <th scope="col" class="n">{AGREEMENT_LABELS.agree}</th>
          {#if group.directed}
            {#each sides as side}<th scope="col" class="n"><bdi>{side}</bdi> stricter</th>{/each}
          {/if}
        </tr>
      </thead>
      <tbody>
        {#each group.rows as row (row.item)}
          {@const item = items.find((i) => i.item === row.item)}
          {@const r = row.reading}
          <tr class:question={item?.question}>
            <th scope="row">
              <button
                type="button"
                aria-expanded={open[row.item] ?? false}
                onclick={() => (open[row.item] = !open[row.item])}
                ><span aria-hidden="true">{open[row.item] ? "▾" : "▸"}</span> {itemLabel(row.item)}</button
              >
            </th>
            <td class="n">{row.tally.papers.length}</td>
            <td class="n">{r.comparisons}</td>
            <td class="n">{percent(r.same, r.comparisons)} <span class="muted">({r.same})</span></td>
            {#if group.directed}
              <td class="n">{r.a_higher_risk}</td>
              <td class="n">{r.b_higher_risk}</td>
            {/if}
          </tr>
          {#if open[row.item] && item}
            <tr class="detail">
              <td colspan={columns}>
                {#if item.question}<p>{item.question}</p>{/if}
                <table class="counts">
                  <thead>
                    <tr>
                      <td><bdi>{sides[0]}</bdi> ↓ / <bdi>{sides[1]}</bdi> →</td>
                      {#each item.values as v}<th scope="col">{valueLabel(item, v)}</th>{/each}
                    </tr>
                  </thead>
                  <tbody>
                    {#each item.values as v, i}
                      <tr>
                        <th scope="row">{valueLabel(item, v)}</th>
                        {#each row.tally.counts[i] as n, j}<td class="n" class:same={i === j}>{n}</td>{/each}
                      </tr>
                    {/each}
                  </tbody>
                </table>
                {#each rowNotes(row, sides) as note}<p class="muted">{note}</p>{/each}
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  section {
    margin-block: 1rem;
    font-family: var(--sans);
  }
  h3 {
    margin: 0 0 0.25rem;
    font-size: 1rem;
    color: var(--accent);
    overflow-wrap: anywhere;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    font-size: 0.9rem;
  }
  th,
  td {
    padding: 0.25rem 0.6rem;
    border-bottom: 1px solid var(--rule);
    text-align: left;
    font-weight: normal;
  }
  thead th,
  thead th.n {
    white-space: normal;
    font-weight: 600;
    vertical-align: bottom;
    max-width: 12rem;
    /* Not `anywhere`: on a narrow window the table scrolls, its words stay whole. */
    overflow-wrap: break-word;
  }
  .n {
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  th button {
    border: none;
    padding: 0;
    text-align: left;
    white-space: nowrap;
  }
  .question th {
    padding-left: 1.8rem;
  }
  .detail > td {
    padding-left: 1.8rem;
  }
  .detail p {
    margin: 0.35rem 0;
    max-width: 45rem;
  }
  .counts .same {
    font-weight: 700;
    background: var(--bubble-bg);
  }
</style>
