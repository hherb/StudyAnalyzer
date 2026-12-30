<script lang="ts">
  /**
   * One item's counts in a table of the Agreement screen: side A's values down,
   * side B's across, with the item's question and what the figures leave unsaid
   * (`rowNotes`).
   * `row`: the item's tally and reading; `item`: its wording and values;
   * `sides`: what A and B are called (`sideNames`).
   */
  import type { AgreementItem, AgreementRow } from "../lib/api";
  import { rowNotes, valueLabel } from "../lib/agreement";

  let { row, item, sides }: { row: AgreementRow; item: AgreementItem; sides: [string, string] } = $props();
</script>

{#if item.question}<p>{item.question}</p>{/if}
<table>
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

<style>
  p {
    margin: 0.35rem 0;
    max-width: 45rem;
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
  thead th {
    font-weight: 600;
    vertical-align: bottom;
    max-width: 12rem;
    overflow-wrap: break-word;
  }
  .n {
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .same {
    font-weight: 700;
    background: var(--bubble-bg);
  }
</style>
