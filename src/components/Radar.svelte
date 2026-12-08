<script lang="ts">
  /**
   * One Overview radar in plain SVG (design 2026-12-07, §4): the rings, a spoke
   * per axis, and a shape per model in its colour, filled faintly, under the
   * reviewer's own appraisal, drawn bold on top in the text colour with no fill. An
   * axis with nothing assessed, or an unreadable value, has no point: the shape
   * breaks there, with a dashed span across the gap (`shapeSegments`), and a
   * shape with a gap has no fill, which would shade the axes it never assessed. The drawing is one image to a
   * screen reader; the table beside it carries the values. The axis labels are
   * buttons laid over the drawing, so they can be clicked and reached by
   * keyboard. The SVG scales to its pane's width.
   * `radar`: the radar to draw.
   * `colourOf(model)`: a model's colour (`modelColours`, unique within the view).
   * `onaxis(key)`: an axis label was clicked. The paper-level retraction axis
   *   opens nothing (`opensTab`), so its label is plain text.
   */
  import type { AxisSpec, AxisValue, OverviewRadar } from "../lib/api";
  import {
    SHARE_RINGS,
    axisLabel,
    opensTab,
    point,
    positionOf,
    radarTitle,
    shapeSegments,
    type Point,
  } from "../lib/overview";

  let {
    radar,
    colourOf,
    onaxis,
  }: { radar: OverviewRadar; colourOf: (model: string) => string; onaxis: (key: string) => void } = $props();

  /** The outer ring's radius, in the drawing's units. */
  const RADIUS = 100;
  /** Room left and right of the rings for the axis labels, in the drawing's units. */
  const MARGIN_X = 80;
  /** Room above and below the rings for the axis labels, in the drawing's units. */
  const MARGIN_Y = 40;
  /** How far outside the outer ring an axis label sits, in the drawing's units. */
  const LABEL_GAP = 8;
  /** A label this close to the vertical (in the drawing's units) is centred over its spoke. */
  const CENTRE_BAND = 1;
  /** A point's dot radius on a model's shape and on the reference, in the drawing's units. */
  const DOT = 3;
  const REFERENCE_DOT = 4;
  /** Ring positions are rounded to this many parts, so 2/4 and 1/2 are one ring, not two lines a pixel apart. */
  const RING_PRECISION = 1e6;
  const WIDTH = 2 * (RADIUS + MARGIN_X);
  const HEIGHT = 2 * (RADIUS + MARGIN_Y);

  let n = $derived(radar.axes.length);

  /** Each ring's position (0 to 1): every axis's category positions, and the share axes' quarters, once each. */
  let rings = $derived.by(() => {
    const at = new Set<number>([1]);
    for (const a of radar.axes) ringsOf(a).forEach((r) => at.add(r));
    return [...at].sort((x, y) => x - y);
  });

  /** One axis's ring positions: category *i* of *n* at (*i*+1)/*n*, a share's at each quarter. */
  function ringsOf(a: AxisSpec): number[] {
    const count = a.scale.kind === "categories" ? a.scale.categories.length : SHARE_RINGS;
    return Array.from({ length: count }, (_, i) => Math.round(((i + 1) / count) * RING_PRECISION) / RING_PRECISION);
  }

  /** An SVG points list. */
  const pts = (ps: Point[]) => ps.map((p) => `${p.x},${p.y}`).join(" ");

  /** The points of a shape's assessed axes, in axis order: its dots. */
  function assessedPoints(values: AxisValue[]): Point[] {
    return values.flatMap((v, i) => {
      const r = positionOf(v);
      return r === null ? [] : [point(i, n, r, RADIUS)];
    });
  }

  /** Where an axis label sits, as percentages of the drawing, and which way it hangs from that point. */
  function labelPlace(i: number): { left: number; top: number; shift: string } {
    const p = point(i, n, 1, RADIUS + LABEL_GAP);
    const tx = Math.abs(p.x) < CENTRE_BAND ? "-50%" : p.x < 0 ? "-100%" : "0";
    const ty = Math.abs(p.y) < CENTRE_BAND ? "-50%" : p.y < 0 ? "-100%" : "0";
    return {
      left: ((p.x + WIDTH / 2) / WIDTH) * 100,
      top: ((p.y + HEIGHT / 2) / HEIGHT) * 100,
      shift: `translate(${tx}, ${ty})`,
    };
  }

  /** The run shapes first, then the reference on top, so the bold outline is never hidden. */
  let ordered = $derived([
    ...radar.shapes.filter((s) => s.source.kind === "run"),
    ...radar.shapes.filter((s) => s.source.kind === "reference"),
  ]);
</script>

<div class="radar">
  <svg
    viewBox="{-WIDTH / 2} {-HEIGHT / 2} {WIDTH} {HEIGHT}"
    role="img"
    aria-label="Radar of {radarTitle(radar)}; the table with it gives its values in words"
  >
    {#each rings as r (r)}
      <circle class="ring" r={r * RADIUS} />
    {/each}
    {#each radar.axes as a, i (a.key)}
      {@const end = point(i, n, 1, RADIUS)}
      <line class="spoke" x1="0" y1="0" x2={end.x} y2={end.y} />
    {/each}
    {#each ordered as shape, k (k)}
      {@const reference = shape.source.kind === "reference"}
      {@const colour = shape.source.kind === "run" ? colourOf(shape.source.model) : "currentColor"}
      {@const seg = shapeSegments(shape.values, RADIUS)}
      <g class="shape" class:reference style:color={colour}>
        <title>{shape.source.kind === "run" ? shape.source.model : "Your appraisal"}</title>
        {#if !reference && n > 0 && shape.values.every((v) => positionOf(v) !== null)}
          <polygon class="fill" points={pts(seg.solid[0])} />
        {/if}
        {#each seg.solid as run, j (j)}
          <polyline points={pts(run)} />
        {/each}
        {#each seg.gaps as [from, to], j (j)}
          <line class="gap" x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
        {/each}
        {#each assessedPoints(shape.values) as p, j (j)}
          <circle class="dot" cx={p.x} cy={p.y} r={reference ? REFERENCE_DOT : DOT} />
        {/each}
      </g>
    {/each}
  </svg>
  {#each radar.axes as a, i (a.key)}
    {@const place = labelPlace(i)}
    {#if opensTab(a.key)}
      <button
        type="button"
        class="axis"
        style:left="{place.left}%"
        style:top="{place.top}%"
        style:transform={place.shift}
        onclick={() => onaxis(a.key)}>{axisLabel(a.key)}</button
      >
    {:else}
      <span class="axis" style:left="{place.left}%" style:top="{place.top}%" style:transform={place.shift}
        >{axisLabel(a.key)}</span
      >
    {/if}
  {/each}
</div>

<style>
  .radar {
    position: relative;
    width: 100%;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
    overflow: visible;
  }
  /* Lines keep their width in pixels however far the drawing is scaled. */
  .ring,
  .spoke,
  .shape * {
    vector-effect: non-scaling-stroke;
  }
  .ring,
  .spoke {
    fill: none;
    stroke: var(--rule);
    stroke-width: 1;
  }
  .shape {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .shape .fill {
    fill: currentColor;
    fill-opacity: 0.12;
    stroke: none;
  }
  .shape.reference {
    stroke-width: 3.5;
  }
  .gap {
    stroke-dasharray: 4 4;
  }
  .dot {
    fill: currentColor;
    stroke: var(--paper-bg);
    stroke-width: 1;
  }
  .axis {
    position: absolute;
    max-width: 22%;
    padding: 0.1rem 0.3rem;
    border: none;
    font-size: 0.75rem;
    line-height: 1.2;
    color: var(--ink);
    text-align: center;
    white-space: normal;
  }
  .axis:hover {
    text-decoration: underline;
    color: var(--accent);
  }
</style>
