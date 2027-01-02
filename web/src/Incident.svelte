<script lang="ts">
  import { num, percent } from './format';
  import type { Selection } from './map/MapView.svelte';
  import type { Snapshot } from './worker/protocol';

  let { snapshot, selection = $bindable() }: { snapshot: Snapshot; selection: Selection } = $props();

  /** The overloaded lines, the first to trip first. */
  const lines = $derived(
    snapshot.lines
      .filter((l) => l.minutes_to_trip !== null)
      .sort((a, b) => (a.minutes_to_trip ?? 0) - (b.minutes_to_trip ?? 0)),
  );
</script>

<section class="panel" aria-label="Incident">
  <h2>Overload: the clock runs slowly</h2>
  <ul>
    {#each lines as line (line.id)}
      <li>
        <button class="link" onclick={() => (selection = { kind: 'line', id: line.id })}>{line.name}</button>
        <span>{percent(line.flow?.loading ?? 0)}</span>
        <strong>trips in {num(line.minutes_to_trip ?? 0, 1)} min</strong>
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    position: absolute;
    top: 98px;
    left: 300px;
    padding: 8px 14px;
    border-left: 5px solid var(--alarm);
  }

  h2 {
    color: var(--alarm);
  }

  ul {
    margin: 4px 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: 12px;
    font-variant-numeric: tabular-nums;
  }

  strong {
    margin-left: auto;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
</style>
