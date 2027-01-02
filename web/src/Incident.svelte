<script lang="ts">
  import { num, percent } from './format';
  import type { Selection } from './map/MapView.svelte';
  import type { Command, Line, Snapshot } from './worker/protocol';

  interface Props {
    snapshot: Snapshot;
    paused: boolean;
    selection: Selection;
    apply: (command: Command) => Promise<boolean>;
  }
  let { snapshot, paused, selection = $bindable(), apply }: Props = $props();

  /** The first to trip first. */
  const overloaded = $derived(
    snapshot.lines
      .filter((l) => l.minutes_to_trip !== null)
      .sort((a, b) => (a.minutes_to_trip ?? 0) - (b.minutes_to_trip ?? 0)),
  );
  /** Trips the player has seen and closed: by line, the loading it tripped at. */
  let seen = $state.raw(new Map<number, number | null>());
  const tripped = $derived(snapshot.lines.filter((l) => l.tripped !== null && seen.get(l.id) !== l.tripped));
  const consumers = $derived(snapshot.substations.flatMap((s) => s.consumers));
  const names = (supply: string) =>
    consumers
      .filter((c) => c.supply === supply)
      .map((c) => c.name)
      .join(', ');
  const dark = $derived(names('dark'));
  const part = $derived(names('part'));
</script>

{#snippet name(line: Line)}
  <button class="link" onclick={() => (selection = { kind: 'line', id: line.id })}>{line.name}</button>
{/snippet}

{#if overloaded.length || tripped.length}
  <section class="panel" aria-label="Incident">
    {#if overloaded.length}
      <h2>Overload: the clock {paused ? 'is paused' : 'runs slowly'}</h2>
      <ul>
        {#each overloaded as line (line.id)}
          <li>
            {@render name(line)}
            <span>{percent(line.flow?.loading ?? 0)}</span>
            <strong>trips in {num(line.minutes_to_trip ?? 0, 1)} min</strong>
          </li>
        {/each}
      </ul>
    {/if}
    {#if tripped.length}
      <header>
        <h2>Tripped by overload{paused ? ': the clock is paused' : ''}</h2>
        <button class="button" onclick={() => (seen = new Map(tripped.map((l) => [l.id, l.tripped])))}>Close</button>
      </header>
      <ul>
        {#each tripped as line (line.id)}
          <li>
            {@render name(line)}
            <span>tripped at {percent(line.tripped ?? 0)}, heat now {percent(line.heat)}</span>
            <button class="button" onclick={() => apply({ do: 'switch_line', id: line.id, closed: true })}>Switch on</button>
          </li>
        {/each}
      </ul>
      {#if dark}<p><strong>Without power:</strong> {dark}</p>{/if}
      {#if part}<p><strong>Partly cut off:</strong> {part}</p>{/if}
    {/if}
  </section>
{/if}

<style>
  section {
    position: absolute;
    top: 98px;
    left: 300px;
    max-width: 620px;
    padding: 8px 14px;
    border-left: 5px solid var(--alarm);
  }

  header,
  li {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  h2 {
    color: var(--alarm);
  }

  ul {
    margin: 4px 0;
    padding: 0;
    list-style: none;
  }

  li {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  header .button,
  li > :last-child {
    margin-left: auto;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
</style>
