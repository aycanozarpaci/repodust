<script lang="ts">
  import { store as s } from '../lib/store.svelte';

  let { command }: { command: string } = $props();
  let copied = $state(false);

  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
    } catch {
      // Some system web views have the clipboard API turned off.
      const area = document.createElement('textarea');
      area.value = command;
      document.body.append(area);
      area.select();
      document.execCommand('copy');
      area.remove();
    }
    copied = true;
    setTimeout(() => (copied = false), 1600);
  }
</script>

<span class="command">
  <code>{command}</code>
  <button class="link" onclick={copy} aria-live="polite">{copied ? s.t.copied : s.t.copy}</button>
</span>

<style>
  .command { display: inline-flex; align-items: baseline; gap: 10px; }
  code { font: 500 13px/1.4 ui-monospace, 'Cascadia Mono', Menlo, monospace; user-select: text; overflow-wrap: anywhere; }
  .link { font-size: 13px; color: var(--muted); }
</style>
