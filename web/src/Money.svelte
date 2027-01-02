<script lang="ts">
  import { meur } from './format';
  import type { Snapshot } from './worker/protocol';

  let { snapshot }: { snapshot: Snapshot } = $props();
  const money = $derived(snapshot.money);
</script>

<section aria-label="Money" data-testid="money">
  <strong>{meur(money.balance)}</strong>
  <p title="The grid fee, if the consumers supplied now stay so">+{meur(money.income_per_month)} a month</p>
</section>

<style>
  section {
    width: 120px;
    font-variant-numeric: tabular-nums;
  }

  strong {
    font-size: 17px;
    line-height: 1.25;
  }

  p {
    font-size: 13px;
    color: var(--ink-2);
    white-space: nowrap;
  }
</style>
