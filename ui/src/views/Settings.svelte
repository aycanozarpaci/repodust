<script lang="ts">
  import { store as s } from '../lib/store.svelte';
  import type { Lang, Mode } from '../lib/types';

  const languages: [Lang | null, string][] = $derived([[null, s.t.system], ['tr', 'Türkçe'], ['en', 'English']]);
  const themes: ['light' | 'dark' | null, string][] = $derived([[null, s.t.system], ['light', s.t.light], ['dark', s.t.dark]]);
  const modes: [Mode, string][] = $derived([['trash', s.t.modeTrash], ['permanent', s.t.modePermanent]]);
</script>

{#snippet choice(name: string, title: string, options: [string | null, string][], value: string | null, pick: (v: any) => void)}
  <fieldset>
    <legend>{title}</legend>
    {#each options as [key, text] (key)}
      <label><input type="radio" {name} checked={value === key} onchange={() => pick(key)} />{text}</label>
    {/each}
  </fieldset>
{/snippet}

<div class="scroll fill">
  <div class="page">
    <h1>{s.t.settingsTitle}</h1>
    {@render choice('language', s.t.language, languages, s.settings.language, (language) => s.save({ language }))}
    {@render choice('theme', s.t.theme, themes, s.settings.theme, (theme) => s.save({ theme }))}
    {@render choice('mode', s.t.defaultMode, modes, s.settings.mode, (mode) => s.save({ mode }))}

    <h2>{s.t.excluded}</h2>
    <ul class="excluded">
      {#each s.settings.exclude as path (path)}
        <li>
          <span class="path">{path}</span>
          <button class="link" onclick={() => s.save({ exclude: s.settings.exclude.filter((p) => p !== path) })}>{s.t.remove}</button>
        </li>
      {:else}
        <li class="muted">{s.t.excludedEmpty}</li>
      {/each}
    </ul>

    <h2>{s.t.neverTitle}</h2>
    <ul class="never">
      {#each s.t.neverItems as item (item)}<li>{item}</li>{/each}
    </ul>
    <p class="muted version">RepoDust {s.boot?.version}</p>
  </div>
</div>

<style>
  .fill { flex: 1; min-height: 0; }
  fieldset { border: 0; margin: 22px 0 0; padding: 0; display: flex; flex-wrap: wrap; gap: 8px 22px; }
  legend { font-weight: 620; font-size: 15px; padding: 0 0 9px; }
  label { display: flex; align-items: center; gap: 8px; cursor: pointer; }
  h2 { font-size: 15px; margin: 30px 0 8px; }
  .excluded li { display: flex; justify-content: space-between; gap: 20px; padding: 6px 0; }
  .never { list-style: disc; padding-left: 18px; display: grid; gap: 4px; }
  .version { margin-top: 34px; font-size: 13px; }
</style>
