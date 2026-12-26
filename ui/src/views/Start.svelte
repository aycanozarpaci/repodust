<script lang="ts">
  import { api } from '../lib/api';
  import { store as s } from '../lib/store.svelte';

  const options = $derived([...new Set([...(s.boot?.suggested ?? []), ...s.settings.roots])]);
  const ready = $derived(s.settings.wholeComputer || s.settings.roots.length > 0);

  function toggle(path: string, on: boolean) {
    s.settings.roots = on ? [...s.settings.roots, path] : s.settings.roots.filter((r) => r !== path);
  }

  async function add() {
    const path = await api.pickFolder();
    if (!path) return;
    s.settings.wholeComputer = false;
    if (!s.settings.roots.includes(path)) s.settings.roots = [...s.settings.roots, path];
  }
</script>

<div class="start scroll">
  <div class="inner">
    <h1>{s.t.startTitle}</h1>
    <p class="muted">{s.t.startLead}</p>

    <label class="choice">
      <input type="radio" name="scope" checked={s.settings.wholeComputer} onchange={() => (s.settings.wholeComputer = true)} />
      <span><strong>{s.t.wholeComputer}</strong> <span class="path">{s.boot?.whole.join('  ')}</span></span>
    </label>
    <label class="choice">
      <input type="radio" name="scope" checked={!s.settings.wholeComputer} onchange={() => (s.settings.wholeComputer = false)} />
      <strong>{s.t.chosenFolders}</strong>
    </label>

    <div class={["folders", { dim: s.settings.wholeComputer }]}>
      {#each options as path (path)}
        <label>
          <input type="checkbox" disabled={s.settings.wholeComputer} checked={s.settings.roots.includes(path)}
            onchange={(e) => toggle(path, e.currentTarget.checked)} />
          <span>{path}</span>
        </label>
      {:else}
        <p class="muted">{s.t.noFolderYet}</p>
      {/each}
      <button class="link" onclick={add}>{s.t.addFolder}</button>
    </div>

    <button class="button primary large" disabled={!ready} onclick={() => s.scan()}>{s.t.startScan}</button>
  </div>
</div>

<style>
  .start { flex: 1; display: flex; }
  .inner { margin: auto; width: 100%; max-width: 560px; padding: 32px 24px; display: flex; flex-direction: column; align-items: flex-start; }
  h1 { margin-bottom: 8px; }
  .choice { display: flex; align-items: center; gap: 11px; margin-top: 22px; font-size: 15px; cursor: pointer; }
  .choice + .choice { margin-top: 12px; }
  strong { font-weight: 580; }
  .choice .path { margin-left: 8px; font-size: 14px; cursor: inherit; }
  .folders { display: flex; flex-direction: column; align-items: flex-start; gap: 9px; margin: 13px 0 28px 28px; }
  .folders label { display: flex; align-items: center; gap: 10px; cursor: pointer; overflow-wrap: anywhere; }
  .dim label { color: var(--muted); }
</style>
