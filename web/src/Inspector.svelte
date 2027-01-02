<script lang="ts">
  import { halfMonthOf, meur, num, percent, timeOf } from './format';
  import { CAUSE, SUPPLY } from './map/look';
  import type { Selection } from './map/MapView.svelte';
  import type { Command, Snapshot, Works } from './worker/protocol';

  interface Props {
    snapshot: Snapshot;
    selection: Selection;
    apply: (command: Command) => Promise<boolean>;
  }
  let { snapshot, selection = $bindable(), apply }: Props = $props();

  const substation = $derived(selection?.kind === 'substation' ? snapshot.substations.find((s) => s.id === selection?.id) : undefined);
  const line = $derived(selection?.kind === 'line' ? snapshot.lines.find((l) => l.id === selection?.id) : undefined);
  const nameOf = (id: number) => snapshot.substations.find((s) => s.id === id)?.name;
  const closed = $derived(!!line && line.closed.every((c) => c));
  const balance = $derived(snapshot.balance);
</script>

{#snippet being_built(works: Works)}
  <p>Being built: {percent(works.built)}. Ready in {halfMonthOf(works.ready_on)}, {timeOf(works.ready_on)}.</p>
{/snippet}

{#if substation}
  <header>
    <h2>{substation.name}</h2>
    <button class="button" onclick={() => (selection = null)}>Close</button>
  </header>
  <dl class="values">
    <dt>Voltage</dt>
    <dd class={{ warning: substation.low_voltage }}>
      {#if substation.voltage === null}none{:else}{num(substation.voltage * substation.kv, 1)} kV ({num(substation.voltage, 3)} pu){/if}
    </dd>
  </dl>
  {#if substation.works}{@render being_built(substation.works)}{/if}
  {#each substation.plants as plant (plant.id)}
    <h3>{plant.name}</h3>
    <dl class="values">
      <dt>Output</dt>
      <dd>{num(plant.p, 1)} of {num(plant.p_max)} MW</dd>
      <dt>Reactive power</dt>
      <dd>{num(plant.q, 1)} Mvar</dd>
      <dt>Efficiency</dt>
      <dd>{percent(plant.efficiency)}</dd>
    </dl>
  {/each}
  {#each substation.consumers as consumer (consumer.id)}
    <h3>{consumer.name}</h3>
    <dl class="values">
      <dt>Demand</dt>
      <dd>{num(consumer.demand, 1)} MW</dd>
      <dt>Highest this year</dt>
      <dd>{num(consumer.peak, 1)} MW</dd>
      <dt>Served</dt>
      <dd>{num(consumer.served, 1)} MW</dd>
      <dt>Feeders with supply</dt>
      <dd>{consumer.feeders_on} of {consumer.feeders}</dd>
    </dl>
    <p class={{ full: 'good', waiting: 'warning', part: 'alarm', dark: 'alarm' }[consumer.supply]}>{SUPPLY[consumer.supply]}</p>
    {#if consumer.cause}<p>{CAUSE[consumer.cause]}</p>{/if}
  {/each}
  {#if substation.lines.length}
    <h3>Lines</h3>
    <ul>
      {#each substation.lines as id (id)}
        {const l = $derived(snapshot.lines.find((l) => l.id === id))}
        {#if l}
          <li>
            <button class="link" onclick={() => (selection = { kind: 'line', id })}>to {nameOf(l.from === substation.id ? l.to : l.from)}</button>
            <span>{l.works ? 'being built' : l.flow ? percent(l.flow.loading) : 'off'}</span>
          </li>
        {/if}
      {/each}
    </ul>
  {:else}
    <p>No lines yet. Drag from here to another substation to build one.</p>
  {/if}
  {#if substation.own}
    {const n = $derived(substation.lines.length)}
    <button class="button remove" onclick={() => apply({ do: 'remove_substation', id: substation.id })}>
      Remove substation{n ? ` and ${n} ${n === 1 ? 'line' : 'lines'}` : ''}
    </button>
  {/if}
{:else if line}
  <header>
    <h2>{line.name}</h2>
    <button class="button" onclick={() => (selection = null)}>Close</button>
  </header>
  <dl class="values">
    {#if line.works}
      <dt>Rating</dt>
      <dd>{num(line.rating_a)} A</dd>
    {:else if line.flow}
      {const forward = $derived(line.flow.p[0] >= 0)}
      <dt>Loading</dt>
      <dd class={{ alarm: line.flow.loading > 1 }}>{percent(line.flow.loading)}</dd>
      {#if line.minutes_to_trip !== null}
        <dt>Trips in</dt>
        <dd class="alarm">{num(line.minutes_to_trip, 1)} min</dd>
      {/if}
      <dt>Current</dt>
      <dd>{num(line.flow.amps)} of {num(line.rating_a)} A</dd>
      <dt>Into {nameOf(forward ? line.to : line.from)}</dt>
      <dd>{num(Math.abs(line.flow.p[forward ? 1 : 0]), 1)} MW</dd>
      <dt>Losses</dt>
      <dd>{num(line.flow.losses, 2)} MW</dd>
    {:else}
      <dt>Loading</dt>
      <dd>no voltage</dd>
      <dt>Rating</dt>
      <dd>{num(line.rating_a)} A</dd>
    {/if}
    {#if !line.works}
      <dt>Conductor's temperature rise</dt>
      <dd>{percent(line.heat)}</dd>
    {/if}
    <dt>Length</dt>
    <dd>{num(line.length_km, 1)} km</dd>
    <dt>Circuit</dt>
    <dd>{num(line.kv)} kV, {line.conductor}</dd>
  </dl>
  {#if line.tripped !== null}<p class="alarm">Tripped by its overload protection</p>{/if}
  {#if line.works}{@render being_built(line.works)}{/if}
  <div class="actions">
    {#if !line.works}
      <button class="button" onclick={() => apply({ do: 'switch_line', id: line.id, closed: !closed })}>{closed ? 'Switch off' : 'Switch on'}</button>
    {/if}
    <button class="button remove" onclick={() => apply({ do: 'remove_line', id: line.id })}>
      {line.works ? `Give up, ${meur(line.works.refund)} back` : 'Remove line'}
    </button>
  </div>
{:else}
  <h2>Island balance</h2>
  <dl class="values" data-testid="balance">
    <dt>Production</dt>
    <dd>{num(balance.production, 1)} MW</dd>
    <dt>Demand connected</dt>
    <dd>{num(balance.demand, 1)} MW</dd>
    <dt>Served</dt>
    <dd class={{ alarm: balance.served < balance.demand }}>{num(balance.served, 1)} MW</dd>
    <dt>Losses</dt>
    <dd>{num(balance.losses, 1)} MW</dd>
    <dt>Capacity left</dt>
    <dd>{num(balance.capacity - balance.production, 1)} MW</dd>
  </dl>
  <h3>Since the start</h3>
  <dl class="values">
    <dt>Earned</dt>
    <dd>{meur(snapshot.money.earned)}</dd>
    <dt>Spent on building</dt>
    <dd>{meur(snapshot.money.spent)}</dd>
    <dt>Energy served</dt>
    <dd>{num(snapshot.energy.served_mwh / 1000, 2)} GWh</dd>
    <dt>Energy not served</dt>
    <dd class={{ alarm: snapshot.energy.not_served_mwh > 0 }}>{num(snapshot.energy.not_served_mwh / 1000, 2)} GWh</dd>
    <dt>Lost in lines</dt>
    <dd>{num(snapshot.energy.losses_mwh / 1000, 2)} GWh</dd>
  </dl>
{/if}

<style>
  header {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 8px;
  }

  h3 {
    margin-top: 6px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    justify-content: space-between;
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

  .actions {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }

  .remove {
    color: var(--alarm);
  }
</style>
