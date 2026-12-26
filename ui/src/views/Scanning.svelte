<script lang="ts">
  import { api } from '../lib/api';
  import { shortenPath } from '../lib/format';
  import { store as s } from '../lib/store.svelte';
  import { KINDS } from '../lib/strata';

  const p = $derived(s.progress);
  // The core grows with the size found but never fills up, because the total is not known in advance.
  const fill = $derived(p ? 1 - 1 / (1 + p.bytes / (12 * 1024 ** 3)) : 0);
</script>

<div class="scanning">
  <div class="tube" aria-hidden="true">
    <div class="column" style:height="{fill * 100}%">
      {#each KINDS as kind (kind)}
        {#if p?.byKind[kind]}<span class="k-{kind}" style:flex-grow={p.byKind[kind]}></span>{/if}
      {/each}
    </div>
  </div>
  <div class="text">
    <h2>{s.t.scanning}</h2>
    <p class="amount">{s.size(p?.bytes ?? 0)}</p>
    <p class="muted">{s.t.foundSoFar}, {s.t.foldersVisited(s.number(p?.dirs ?? 0))}</p>
    <p class="path">{shortenPath(p?.current ?? '')}</p>
    <button class="button" onclick={() => api.cancel()}>{s.t.stop}</button>
  </div>
</div>

<style>
  .scanning { margin: auto; display: flex; align-items: center; gap: 44px; }
  .tube { width: 104px; height: 340px; border-radius: 10px; background: var(--ground); display: flex; align-items: flex-end; overflow: hidden; }
  .column { width: 100%; display: flex; flex-direction: column; gap: 2px; transition: height 240ms ease-out; }
  .column span { background: var(--c); min-height: 3px; flex-basis: 0; }
  .text { width: 400px; }
  .amount { font-size: 54px; line-height: 1.1; font-weight: 640; font-stretch: 116%; letter-spacing: -0.02em; margin: 6px 0 4px; }
  .path { height: 42px; margin: 14px 0 18px; font-size: 13px; }
</style>
