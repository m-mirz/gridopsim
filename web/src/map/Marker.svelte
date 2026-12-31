<script lang="ts">
  import type { Substation } from '../worker/protocol';

  let { substation }: { substation: Substation } = $props();

  const kind = $derived(substation.plants.length ? 'plant' : (substation.consumers[0]?.kind ?? 'own'));
  const live = $derived(substation.voltage !== null);
</script>

<!-- A generator by its IEC symbol; the others by what they are. Hollow without a voltage. -->
<svg viewBox="-16 -16 32 32" class={[kind, { live }]} aria-hidden="true">
  {#if kind === 'plant'}
    <circle r="13" />
    <path class="sign" d="M-7 1.5c2.3-6 4.7-6 7 0s4.7 6 7 0" />
  {:else if kind === 'town'}
    <rect x="-13" y="-13" width="26" height="26" rx="3" />
    <path class="sign fill" d="M-9 8v-8l4-4 4 4v8zM1 8V-7h8V8z" />
  {:else if kind === 'factory'}
    <rect x="-13" y="-13" width="26" height="26" rx="3" />
    <path class="sign fill" d="M-9 8V-7h3.5v7l5-4v4l5-4v4l4.5-4V8z" />
  {:else}
    <circle r="6.5" />
  {/if}
</svg>

<style>
  svg {
    width: 32px;
    height: 32px;
    display: block;
    overflow: visible;
  }

  circle,
  rect {
    fill: #fff;
    stroke: #6d777c;
    stroke-width: 2;
  }

  .sign {
    fill: none;
    stroke: #6d777c;
    stroke-width: 2.2;
  }

  .sign.fill {
    fill: #6d777c;
    stroke: none;
  }

  .live circle,
  .live rect,
  .live.own circle {
    fill: var(--ink);
    stroke: #fff;
  }

  .live .sign {
    stroke: #fff;
  }

  .live .sign.fill {
    fill: #fff;
    stroke: none;
  }
</style>
