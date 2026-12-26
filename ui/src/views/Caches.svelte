<script lang="ts">
  import CopyCommand from '../parts/CopyCommand.svelte';
  import Group, { type GroupItem } from '../parts/Group.svelte';
  import SelectionBar from '../parts/SelectionBar.svelte';
  import { DAY, sumSize } from '../lib/selection';
  import { store as s } from '../lib/store.svelte';
  import type { Finding } from '../lib/types';
  import { SvelteSet } from 'svelte/reactivity';

  let { onclean }: { onclean: (findings: Finding[]) => void } = $props();
  const open = new SvelteSet<string>();

  // Versions covered by the same rule (Gradle 8.5, 9.0...) go under one heading.
  const groups = $derived.by(() => {
    const byRule = new Map<string, Finding[]>();
    for (const f of s.caches ?? []) byRule.set(f.rule, [...(byRule.get(f.rule) ?? []), f]);
    return [...byRule]
      .map(([rule, findings]): GroupItem => {
        const newest = Math.max(0, ...findings.map((f) => f.modified ?? 0));
        const days = newest ? Math.max(0, Math.floor((Date.now() / 1000 - newest) / DAY)) : null;
        return { key: rule, title: s.text(s.rule(rule)?.title), subtitle: s.ecosystem(findings[0]!.ecosystem), meta: s.t.age(days), findings };
      })
      .sort((a, b) => sumSize(b.findings) - sumSize(a.findings));
  });
  const max = $derived(Math.max(1, ...groups.map((g) => sumSize(g.findings))));
  const selected = $derived((s.caches ?? []).filter((f) => s.cacheSelection.has(f.id)));

  function toggle(ids: number[], on: boolean) {
    for (const id of ids) on ? s.cacheSelection.add(id) : s.cacheSelection.delete(id);
  }

  const selectSafe = () => toggle((s.caches ?? []).filter((f) => f.safety === 'safe').map((f) => f.id), true);
</script>

<div class="scroll body">
  <div class="intro">
    <div>
      <h2>{s.t.cachesTitle}</h2>
      <p class="muted">{s.t.cachesLead}</p>
    </div>
    <button class="button" disabled={s.cachesLoading} onclick={() => s.scanCaches()}>{s.t.rescan}</button>
  </div>

  {#if s.cachesLoading}
    <p class="wait muted" role="status">{s.t.cachesLoading}<span class="run" aria-hidden="true"></span></p>
  {:else if groups.length === 0}
    <p class="wait muted">{s.t.cachesEmpty}</p>
  {:else}
    <ul>
      {#each groups as g (g.key)}
        <Group item={g} {max} open={open.has(g.key)} selected={s.cacheSelection} ontoggle={toggle}
          onopen={() => open.delete(g.key) || open.add(g.key)} />
      {/each}
    </ul>
  {/if}

  {#if s.docker?.some((d) => d.total > 0)}
    <div class="docker">
      <h2>{s.t.dockerTitle}</h2>
      <p class="muted">{s.t.dockerLead} {s.boot?.os === 'windows' ? s.t.dockerWindows : ''}</p>
      <ul>
        {#each s.docker.filter((d) => d.total > 0) as d (d.kind)}
          <li>
            <strong>{s.t.dockerKind[d.kind]}</strong>
            <span class="muted">{s.t.dockerRow(s.size(d.reclaimable), s.size(d.total))}</span>
            {#if d.command}<CopyCommand command={d.command} />{:else}<span class="muted">{s.t.dockerVolumes}</span>{/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>
<SelectionBar bytes={sumSize(selected)} onclean={() => onclean(selected)}
  summary={selected.length ? s.t.selectionCaches(selected.reduce((n, f) => n + f.targets.length, 0)) : ''}>
  {#if selected.length}<button class="link" onclick={() => s.cacheSelection.clear()}>{s.t.clearSelection}</button>{/if}
  <button class="link" disabled={!s.caches?.length} onclick={selectSafe}>{s.t.selectSafe}</button>
</SelectionBar>

<style>
  .body { flex: 1; min-height: 0; }
  .intro { display: flex; justify-content: space-between; align-items: flex-start; gap: 24px; padding: 18px 20px 16px; border-bottom: 1px solid var(--line); }
  .wait { padding: 26px 20px; }
  .run { display: block; width: 180px; height: 5px; margin-top: 12px; border-radius: 3px; background: linear-gradient(90deg, var(--line) 0 35%, var(--muted) 50%, var(--line) 65% 100%) 0 / 300% 100%; animation: run 1.4s linear infinite; }
  @keyframes run { from { background-position: 100% 0; } to { background-position: 0 0; } }
  .docker { padding: 26px 20px 30px; }
  .docker ul { margin-top: 10px; }
  .docker li { display: grid; grid-template-columns: 150px 230px minmax(0, 1fr); gap: 12px; padding: 8px 0; border-top: 1px solid var(--line); align-items: baseline; }
  strong { font-weight: 560; }
</style>
