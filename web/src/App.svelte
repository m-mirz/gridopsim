<script lang="ts">
  import About from './About.svelte';
  import { halfMonthOf, num, timeOf } from './format';
  import Gas from './Gas.svelte';
  import Incident from './Incident.svelte';
  import Inspector from './Inspector.svelte';
  import MapView, { type Selection, type Tool } from './map/MapView.svelte';
  import Money from './Money.svelte';
  import { Client, type WorkerLike } from './worker/client';
  import type { Command, Point, Snapshot } from './worker/protocol';

  const SPEEDS = [
    { speed: 0, label: 'Pause' },
    { speed: 1, label: '1×' },
    { speed: 4, label: '4×' },
    { speed: 16, label: '16×' },
  ];
  const TOOLS: { tool: Tool; label: string; key: string }[] = [
    { tool: 'select', label: 'Select', key: '1' },
    { tool: 'line', label: '110 kV line', key: '2' },
    { tool: 'substation', label: 'Substation', key: '3' },
  ];

  let coast = $state.raw<Point[] | null>(null);
  let snapshot = $state.raw<Snapshot | null>(null);
  let ms = $state(0);
  let speed = $state(0);
  /** The one to go back to after a pause. */
  let resumed = 1;
  let tool: Tool = $state('select');
  let selection = $state<Selection>(null);
  let stopped = $state('');
  let notice = $state('');
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  let map = $state<MapView | undefined>();
  let about: About;

  const client = new Client(new Worker(new URL('./worker/worker.ts', import.meta.url), { type: 'module' }) as WorkerLike, {
    snapshot: (s, took) => {
      // A trip stops the clock, so that there is time to see what happened.
      const open = (of: Snapshot | null) => of?.lines.filter((l) => l.tripped !== null).map((l) => l.id) ?? [];
      const before = open(snapshot);
      if (open(s).some((id) => !before.includes(id))) {
        resumed = 1;
        run(0);
      }
      // An incident starts at normal speed, and so does what comes after it.
      if (s.incident && !snapshot?.incident) {
        resumed = 1;
        if (speed > 1) run(1);
      }
      snapshot = s;
      ms = took;
    },
    stopped: (error) => (stopped = error),
  });

  /** The island's number, in the address so that it can be shared and played again. */
  const seed = Number(new URLSearchParams(location.search).get('island') ?? 1) >>> 0;
  client.ask('start', { seed }).then(
    (c) => (coast = c),
    (error) => (stopped = String(error)),
  );

  const waiting = $derived(!!snapshot && snapshot.lines.length === 0);
  /** Something is being built, but the clock has not run yet. */
  const building = $derived(!!snapshot && snapshot.now === 0 && speed === 0 && snapshot.lines.some((l) => l.works));
  const events = $derived(snapshot?.events.slice(-5).reverse() ?? []);

  function say(text: string) {
    notice = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice = ''), 4000);
  }

  /** Whether it was done. If not, the player is told why. */
  async function apply(command: Command): Promise<boolean> {
    try {
      const refusal = await client.ask('apply', { command });
      if (refusal) say(refusal);
      return !refusal;
    } catch (error) {
      say(String(error));
      return false;
    }
  }

  function run(at: number) {
    if (at) resumed = at;
    speed = at;
    client.ask('speed', { speed: document.hidden ? 0 : at });
  }

  function anotherIsland() {
    const url = new URL(location.href);
    url.searchParams.set('island', String(Math.floor(Math.random() * 1e6)));
    location.href = url.href;
  }

  function key(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
    // A focused button keeps Space and Enter.
    if (event.key === ' ' && !(event.target instanceof HTMLButtonElement)) run(speed ? 0 : resumed);
    else if (map?.key(event)) return event.preventDefault();
    else if (event.key === 'Escape') [tool, selection] = ['select', null];
    else tool = TOOLS.find((t) => t.key === event.key)?.tool ?? tool;
  }
</script>

<!-- A game nobody looks at stands still. -->
<svelte:document onvisibilitychange={() => client.ask('speed', { speed: document.hidden ? 0 : speed })} />
<svelte:window onkeydown={key} />

{#if snapshot && coast}
  <MapView
    bind:this={map}
    bind:tool
    bind:selection
    {coast}
    {snapshot}
    {apply}
    quote={(command) => client.ask('quote', { command })}
    quoteRoute={(from, over) => client.ask('quoteRoute', { from, over })}
    onfail={say}
  />

  <div class="top panel">
    <div class="date" data-testid="date" title="Each month is played as two days">
      <strong>{halfMonthOf(snapshot.date)}</strong>
      <span>year {snapshot.date.year}, {timeOf(snapshot.date)}</span>
    </div>
    <div class="group" role="group" aria-label="Speed">
      {#each SPEEDS as s (s.speed)}
        <button class="button" aria-pressed={speed === s.speed} onclick={() => run(s.speed)}>{s.label}</button>
      {/each}
    </div>
    <Gas {snapshot} />
    <Money {snapshot} />
  </div>

  <div class="tools panel" role="group" aria-label="Tools">
    {#each TOOLS as t (t.tool)}
      <button class="button" aria-pressed={tool === t.tool} title="Key {t.key}" onclick={() => (tool = t.tool)}>{t.label}</button>
    {/each}
  </div>

  <aside class="panel" aria-label="Details">
    <Inspector {snapshot} bind:selection {apply} />
  </aside>

  <ol class="events" aria-label="Events" aria-live="polite">
    {#each events as event (event.id)}
      <li class={event.tone}>{event.text}</li>
    {/each}
  </ol>

  <Incident {snapshot} paused={speed === 0} bind:selection {apply} />
  {#if waiting}
    <p class="hint panel">Drag from Port Meridian to a consumer to build a 110 kV line. Let go over land to add a bend.</p>
  {:else if building}
    <p class="hint panel">Building takes time: press Space to start the clock.</p>
  {/if}

  <footer>
    <button class="link" onclick={() => about.open()}>About the model</button>
    <button class="link" onclick={anotherIsland}>Another island</button>
    <span data-testid="tick-time">{num(ms, 1)} ms per tick</span>
  </footer>
{:else if !stopped}
  <p class="loading">Loading the island…</p>
{/if}

{#if notice}<p class="notice" role="alert">{notice}</p>{/if}
{#if stopped}
  <div class="stopped panel" role="alert">
    <h2>The game has stopped</h2>
    <p>This is a mistake in the program: {stopped}</p>
    <button class="button" onclick={() => location.reload()}>Start again</button>
  </div>
{/if}
<About bind:this={about!} />

<style>
  .top {
    position: absolute;
    top: 12px;
    left: 12px;
    display: flex;
    align-items: center;
    gap: 22px;
    padding: 8px 16px;
  }

  .date {
    display: grid;
    width: 122px;
    font-variant-numeric: tabular-nums;
  }

  .date strong {
    display: block;
    font-size: 17px;
    line-height: 1.25;
  }

  .date strong::first-letter {
    text-transform: uppercase;
  }

  .date span {
    font-size: 13px;
    color: var(--ink-2);
  }

  .group,
  .tools {
    display: flex;
    gap: 4px;
  }

  .tools {
    position: absolute;
    top: 98px;
    left: 12px;
    padding: 6px;
  }

  aside {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 300px;
    max-height: calc(100% - 24px);
    overflow: auto;
    padding: 14px 16px;
    display: grid;
    gap: 6px;
  }

  .events {
    position: absolute;
    left: 14px;
    bottom: 38px;
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 3px;
    justify-items: start;
    pointer-events: none;
  }

  .events li {
    padding: 2px 8px;
    border-radius: 4px;
    background: rgb(251 252 250 / 0.88);
  }

  .events li:not(:first-child) {
    opacity: 0.72;
  }

  .hint {
    position: absolute;
    top: 98px;
    left: 300px;
    max-width: 340px;
    padding: 8px 14px;
    pointer-events: none;
  }

  footer {
    position: absolute;
    left: 14px;
    bottom: 10px;
    display: flex;
    gap: 14px;
    font-size: 13px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }

  .notice {
    position: absolute;
    top: 98px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 14px;
    border-radius: 5px;
    background: var(--alarm);
    color: #fff;
  }

  .loading {
    padding: 24px;
  }

  .stopped {
    position: absolute;
    top: 40%;
    left: 50%;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 10px;
    justify-items: start;
    max-width: 440px;
    padding: 20px 24px;
  }
</style>
