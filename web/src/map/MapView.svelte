<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { meur, num, percent } from '../format';
  import type { Command, Point, Quote, Snapshot, Substation } from '../worker/protocol';
  import { distance, distanceTo, lengthOf } from './geometry';
  import { SUPPLY } from './look';
  import Marker from './Marker.svelte';
  import { MapScene } from './scene';
  import { fitted, panned, scaleBar, toScreen, toWorld, zoomed, type View } from './view';

  export type Tool = 'select' | 'line' | 'substation';
  export type Selection = { kind: 'substation' | 'line'; id: number } | null;

  interface Props {
    coast: Point[];
    snapshot: Snapshot;
    tool: Tool;
    selection: Selection;
    apply: (command: Command) => Promise<boolean>;
    quote: (command: Command) => Promise<Quote>;
    quoteRoute: (from: number, over: Point[]) => Promise<Quote>;
    onfail: (why: string) => void;
  }
  let { coast, snapshot, tool = $bindable(), selection = $bindable(), apply, quote, quoteRoute, onfail }: Props = $props();

  /** Pixels within which the pointer is at something. */
  const NEAR = { substation: 22, line: 9 };
  /** Pixels the pointer moves before a press is a drag. */
  const DRAG = 5;
  const MARGIN = { top: 90, right: 330, bottom: 40, left: 40 };

  let canvas: HTMLCanvasElement;
  let area: HTMLDivElement;
  let scene = $state<MapScene | undefined>();
  let view: View = $state({ x: 0, y: 0, scale: 8, width: 1, height: 1 });

  /** Whether the map has its size and shows the island: before that, nothing has its place yet. */
  let placed = $state(false);

  /** A line being drawn: from a substation, over bends, to the pointer. */
  let draft = $state<{ from: Substation; bends: Point[] } | null>(null);
  let pointer = $state<Point | null>(null);
  let answer = $state<Quote | null>(null);
  /** What the pointer pressed, until it is released. */
  let press = $state<{ at: Point; on: Substation | null; dragged: boolean; pans: boolean } | null>(null);

  const over = $derived(pointer && nearest(pointer));
  const target = $derived(draft && over && over.id !== draft.from.id ? over : null);
  const cursor = $derived(target ? target.at : pointer && toWorld(view, pointer));
  const route = $derived(draft && cursor ? [draft.from.at, ...draft.bends, cursor] : null);
  const length = $derived(route ? lengthOf(route) : 0);
  const bar = $derived(scaleBar(view, 120));

  function nearest(at: Point): Substation | null {
    let [best, least]: [Substation | null, number] = [null, NEAR.substation];
    for (const s of snapshot.substations) {
      const d = distance(toScreen(view, s.at), at);
      if (d <= least) [best, least] = [s, d];
    }
    return best;
  }

  function lineAt(at: Point): number | null {
    const place = toWorld(view, at);
    let [best, least]: [number | null, number] = [null, NEAR.line / view.scale];
    for (const [id, route] of scene?.routes() ?? []) {
      const d = distanceTo(route, place);
      if (d <= least) [best, least] = [id, d];
    }
    return best;
  }

  onMount(() => {
    try {
      scene = new MapScene(canvas);
    } catch (error) {
      onfail(`The map needs WebGL 2, which this browser does not give: ${error}`);
      return;
    }
    const observer = new ResizeObserver(() => {
      view = { ...view, width: area.clientWidth, height: area.clientHeight };
      if (!placed) fit();
      placed = true;
    });
    observer.observe(area);
    return () => {
      observer.disconnect();
      scene?.dispose();
    };
  });

  $effect(() => scene?.setView(view));
  $effect(() => scene?.setCoast(coast));
  $effect(() => scene?.setLines(snapshot.lines, selection?.kind === 'line' ? selection.id : null));
  $effect(() => scene?.setDraft(route && { route, refused: !!answer?.refusal }));

  // What the game says to the line or substation as it would be. Answers that come late are dropped.
  $effect(() => {
    let current = true;
    let asked: Promise<Quote> | null = null;
    if (draft && target) {
      asked = quote({ do: 'build_line', from: draft.from.id, to: target.id, bends: $state.snapshot(draft.bends) as Point[] });
    } else if (draft && cursor) {
      asked = quoteRoute(draft.from.id, [...($state.snapshot(draft.bends) as Point[]), cursor]);
    } else if (tool === 'substation' && cursor) {
      asked = quote({ do: 'build_substation', at: cursor });
    } else {
      answer = null;
    }
    asked?.then(
      (a) => current && (answer = a),
      () => {},
    );
    return () => (current = false);
  });

  // Another tool ends the drawing.
  $effect(() => {
    void tool;
    untrack(() => (draft = null));
  });
  // As does the loss of where it started.
  $effect(() => {
    if (draft && !snapshot.substations.some((s) => s.id === draft?.from.id)) draft = null;
  });

  export function fit() {
    view = fitted(view, coast, MARGIN);
  }

  const place = (event: PointerEvent | WheelEvent | MouseEvent): Point => {
    const box = area.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };

  function down(event: PointerEvent) {
    pointer = place(event);
    const on = nearest(pointer);
    const left = event.button === 0;
    press = { at: pointer, on, dragged: false, pans: !left || (!draft && !on) };
    area.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    const at = place(event);
    if (press && !press.dragged && distance(press.at, at) > DRAG) {
      press.dragged = true;
      // Pulled out of a substation: a line.
      if (!press.pans && press.on && !draft && tool !== 'substation') {
        draft = { from: press.on, bends: [] };
      }
    }
    if (press?.dragged && press.pans && pointer) view = panned(view, at[0] - pointer[0], at[1] - pointer[1]);
    pointer = at;
  }

  async function up(event: PointerEvent) {
    const was = press;
    press = null;
    if (!was) return;
    pointer = place(event);
    if (was.pans && was.dragged) return;
    if (event.button === 2) {
      draft = null;
      return;
    }
    if (event.button !== 0) return;
    const at = nearest(pointer);
    if (draft) return void (await advance(at, toWorld(view, pointer)));
    if (tool === 'substation') return void (await apply({ do: 'build_substation', at: toWorld(view, pointer) }));
    if (tool === 'line' && at) {
      draft = { from: at, bends: [] };
      return;
    }
    const line = at ? null : lineAt(pointer);
    selection = at ? { kind: 'substation', id: at.id } : line !== null ? { kind: 'line', id: line } : null;
  }

  /** The line being drawn goes on to where the pointer is: to a substation, or over a bend. */
  async function advance(at: Substation | null, to: Point) {
    if (!draft) return;
    const { from } = draft;
    const bends = $state.snapshot(draft.bends) as Point[];
    if (!at) {
      const { refusal } = await quoteRoute(from.id, [...bends, to]);
      if (refusal) onfail(refusal);
      else if (draft) draft = { from, bends: [...bends, to] };
      return;
    }
    if (at.id === from.id) {
      // Back at the start: given up, unless it is the click that began it.
      draft = null;
      return;
    }
    if (await apply({ do: 'build_line', from: from.id, to: at.id, bends })) draft = null;
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    const pixels = event.deltaY * (event.deltaMode === 1 ? 30 : 1);
    view = zoomed(view, Math.exp(-pixels * 0.0015), place(event));
  }

  export function key(event: KeyboardEvent): boolean {
    const middle: Point = [view.width / 2, view.height / 2];
    if (event.key === 'Escape' && draft) draft = null;
    else if (event.key === 'Backspace' && draft?.bends.length) draft = { from: draft.from, bends: draft.bends.slice(0, -1) };
    else if (event.key === '+' || event.key === '=') view = zoomed(view, 1.25, middle);
    else if (event.key === '-') view = zoomed(view, 0.8, middle);
    else if (event.key === 'f') fit();
    else return false;
    return true;
  }

  /** What a substation's label says beneath its name. */
  function about(s: Substation): string {
    const [plant] = s.plants;
    const [consumer] = s.consumers;
    if (plant) return plant.runs ? `${num(plant.p)} of ${num(plant.p_max)} MW` : 'stopped: no gas';
    if (s.works) return `being built: ${percent(s.works.built)}`;
    if (!consumer) return '';
    return consumer.supply === 'waiting' ? `wants up to ${num(consumer.peak)} MW` : `${num(consumer.served)} of ${num(consumer.demand)} MW`;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['map', { drawing: draft || tool !== 'select', panning: press?.dragged && press.pans, over }]}
  bind:this={area}
  data-testid="map"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={() => (press = null)}
  onpointerleave={() => press || (pointer = null)}
  onwheel={wheel}
  oncontextmenu={(e) => e.preventDefault()}
>
  <canvas bind:this={canvas}></canvas>
  {#each placed ? snapshot.substations : [] as s (s.id)}
    {const [x, y] = $derived(toScreen(view, s.at))}
    {const supply = $derived(s.consumers[0]?.supply)}
    <button
      class={[
        'site',
        supply,
        { selected: selection?.kind === 'substation' && selection.id === s.id, near: over?.id === s.id, own: s.own },
      ]}
      style:transform="translate({x}px, {y}px)"
      onclick={() => (selection = { kind: 'substation', id: s.id })}
      title={supply && SUPPLY[supply]}
    >
      <span class="mark"><Marker substation={s} /></span>
      <span class="label">
        <strong>{s.name}</strong>
        {#if about(s)}<small>{about(s)}</small>{/if}
        {#if s.low_voltage}<small class="low">{num(s.voltage ?? 0, 2)} pu</small>{/if}
      </span>
    </button>
  {/each}
  {#if pointer && (draft || tool === 'substation')}
    <div class={['quote', { refused: answer?.refusal }]} style:transform="translate({pointer[0] + 18}px, {pointer[1] + 18}px)" data-testid="quote">
      {#if draft}<strong>{num(length, 1)} km</strong>{/if}
      {answer?.refusal ?? (draft ? (target ? `to ${target.name}` : '') : 'Build a substation here')}
      {#if answer?.cost_meur != null && answer.days !== null}<div>{meur(answer.cost_meur)}, {num(answer.days, 1)} days</div>{/if}
    </div>
  {/if}
  <div class="scale" style:width="{bar * view.scale}px">{bar} km</div>
</div>

<style>
  .map {
    position: absolute;
    inset: 0;
    overflow: hidden;
    touch-action: none;
    user-select: none;
    cursor: grab;
  }

  .map.over {
    cursor: pointer;
  }

  .map.drawing {
    cursor: crosshair;
  }

  .map.panning {
    cursor: grabbing;
  }

  canvas {
    position: absolute;
    width: 100%;
    height: 100%;
  }

  /* The map finds what the pointer is at; these are buttons for the keyboard. */
  .site {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    padding: 0;
    border: 0;
    background: none;
    pointer-events: none;
    color: var(--ink);
    outline: none;
  }

  .mark {
    position: absolute;
    left: -16px;
    top: -16px;
    border-radius: 50%;
  }

  .near .mark,
  .selected .mark,
  .site:focus-visible .mark {
    box-shadow: 0 0 0 4px var(--mark);
  }

  .label {
    position: absolute;
    left: 20px;
    top: -14px;
    display: grid;
    text-align: left;
    white-space: nowrap;
    line-height: 1.2;
    text-shadow:
      0 0 3px #fff,
      0 0 3px #fff,
      0 0 5px #fff;
  }

  .own .label {
    left: 13px;
    top: -9px;
  }

  small {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .waiting small {
    color: var(--warning);
    font-weight: 600;
  }

  .site small.low {
    color: var(--warning);
    font-weight: 600;
  }

  .part small,
  .dark small {
    color: var(--alarm);
    font-weight: 600;
  }

  .quote {
    position: absolute;
    left: 0;
    top: 0;
    padding: 4px 8px;
    border-radius: 4px;
    background: var(--ink);
    color: #fff;
    font-size: 13px;
    white-space: nowrap;
    pointer-events: none;
    font-variant-numeric: tabular-nums;
  }

  .quote.refused {
    background: var(--alarm);
  }

  .scale {
    position: absolute;
    right: 328px;
    bottom: 16px;
    border: 1.5px solid var(--ink);
    border-top: 0;
    padding-bottom: 2px;
    font-size: 12px;
    text-align: center;
    pointer-events: none;
  }
</style>
