<script lang="ts">
  import { monthOf, num } from './format';
  import type { Snapshot } from './worker/protocol';

  let { snapshot }: { snapshot: Snapshot } = $props();

  const gas = $derived(snapshot.gas);
  const next = $derived(gas.deliveries_gwh[0]);
  /** Whether the stock at the present rate is gone before the next delivery. */
  const short = $derived(gas.days_left !== null && gas.days_left < gas.days_to_delivery);
  const outlook = $derived.by(() => {
    if (gas.stock_gwh === 0) return 'Empty: the gas plants stand still';
    if (!gas.empty_on) return 'Nothing is burnt';
    if (short) return `At ${num(gas.burn_mw)} MW empty in ${monthOf(gas.empty_on)}, before the next delivery`;
    return `At ${num(gas.burn_mw)} MW enough until the next delivery`;
  });
  const share = (gwh: number) => `${Math.min(100, (gwh / Math.max(gas.full_gwh, gas.stock_gwh)) * 100)}%`;
</script>

<section aria-label="Gas" data-testid="gas">
  <div class="stock">
    <strong>{num(gas.stock_gwh, 1)} GWh</strong> gas
    <span class="next">
      {#if next}1 Oct: +{num(next, 1)} GWh{:else}No more deliveries{/if}
    </span>
  </div>
  <div class="bar">
    <div class="fill" style:width={share(gas.stock_gwh)}></div>
  </div>
  <p class={{ alarm: gas.stock_gwh === 0, warning: short }}>{outlook}</p>
</section>

<style>
  section {
    width: 330px;
  }

  .stock {
    display: flex;
    gap: 5px;
    align-items: baseline;
    font-variant-numeric: tabular-nums;
  }

  strong {
    font-size: 17px;
  }

  .next {
    margin-left: auto;
    font-size: 13px;
    color: var(--ink-2);
  }

  .bar {
    height: 8px;
    margin: 2px 0 3px;
    border-radius: 2px;
    background: #dfe5e4;
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: var(--gas);
  }

  p {
    font-size: 13px;
    white-space: nowrap;
  }
</style>
