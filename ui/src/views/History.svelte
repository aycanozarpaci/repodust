<script lang="ts">
  import { api } from '../lib/api';
  import { store as s } from '../lib/store.svelte';
  import type { HistoryEntry } from '../lib/types';

  let entries = $state.raw<HistoryEntry[] | null>(null);
  $effect(() => void api.history().then((h) => (entries = h)));
  const total = $derived(entries?.reduce((n, e) => n + e.freed, 0) ?? 0);
</script>

<div class="scroll fill">
  <div class="page">
    <h1>{s.t.historyTitle}</h1>
    {#if entries?.length}
      <p class="muted lead">{s.t.historyTotal(s.size(total))}</p>
      {#each entries as e, i (i)}
        <details>
          <summary>
            <span>{s.date(e.at)}</span>
            <span class="muted">{e.mode === 'trash' ? s.t.modeTrash : s.t.modePermanent}</span>
            <span class="muted">{s.t.historyItems(e.items.length)}</span>
            <strong>{s.size(e.freed)}</strong>
          </summary>
          <ul>
            {#each e.items as item (item.path)}
              <li>
                <span class="path">{item.path}</span>
                <span class="muted">{item.status === 'done' ? s.size(item.freed) : s.t.status(item.status, item.detail)}</span>
              </li>
            {/each}
          </ul>
        </details>
      {/each}
    {:else if entries}
      <p class="muted lead">{s.t.historyEmpty}</p>
    {/if}
  </div>
</div>

<style>
  .fill { flex: 1; min-height: 0; }
  .lead { margin: 6px 0 22px; }
  details { border-top: 1px solid var(--line); }
  summary { display: grid; grid-template-columns: 190px 1fr 110px 90px; gap: 14px; padding: 11px 0; cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary strong { text-align: right; font-weight: 600; }
  li { display: flex; justify-content: space-between; gap: 20px; padding: 5px 0; font-size: 13px; }
  li:last-child { padding-bottom: 14px; }
</style>
