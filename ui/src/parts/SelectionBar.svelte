<script lang="ts">
  import type { Snippet } from 'svelte';
  import { store as s } from '../lib/store.svelte';

  interface Props { bytes: number; summary: string; onclean: () => void; children?: Snippet }
  let { bytes, summary, onclean, children }: Props = $props();
</script>

<footer>
  <p><span class="amount">{s.size(bytes)}</span> <span class="muted">{s.t.selected}{summary ? `, ${summary}` : ''}</span></p>
  <div class="actions">
    {@render children?.()}
    <button class="button primary large" disabled={bytes === 0} onclick={onclean}>{s.t.clean}</button>
  </div>
</footer>

<style>
  footer { flex: none; display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 12px 20px; border-top: 1px solid var(--line); background: var(--raised); }
  p { display: flex; align-items: baseline; gap: 9px; min-width: 0; }
  .amount { font-size: 30px; line-height: 1; font-weight: 640; font-stretch: 114%; letter-spacing: -0.015em; white-space: nowrap; }
  .actions { display: flex; align-items: center; gap: 18px; flex: none; }
</style>
