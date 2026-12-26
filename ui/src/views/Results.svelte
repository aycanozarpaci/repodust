<script lang="ts">
  import Core from '../parts/Core.svelte';
  import Group, { type GroupItem } from '../parts/Group.svelte';
  import SelectionBar from '../parts/SelectionBar.svelte';
  import { ageInDays, sumSize, visibleFindings } from '../lib/selection';
  import { store as s } from '../lib/store.svelte';
  import { KINDS } from '../lib/strata';
  import type { Finding } from '../lib/types';
  import { tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';

  let { onclean }: { onclean: (findings: Finding[]) => void } = $props();

  type Sort = 'size' | 'age' | 'name';
  let query = $state('');
  let sort = $state<Sort>('size');
  const open = new SvelteSet<string>();

  const all = $derived(s.projects.flatMap((p) => p.findings));
  const kinds = $derived(
    KINDS.map((kind) => ({ kind, size: sumSize(all.filter((f) => f.kind === kind)) })).filter((k) => k.size > 0),
  );

  const rows = $derived.by(() => {
    const needle = query.trim().toLocaleLowerCase(s.lang);
    const list = s.projects
      .map((project) => ({ project, findings: visibleFindings(project, s.hidden) }))
      .filter((r) => r.findings.length > 0)
      .filter((r) => !needle || `${r.project.name} ${r.project.path}`.toLocaleLowerCase(s.lang).includes(needle));
    const compare: Record<Sort, (a: (typeof list)[0], b: (typeof list)[0]) => number> = {
      size: (a, b) => sumSize(b.findings) - sumSize(a.findings),
      // Oldest first; those without a date go last.
      age: (a, b) => (a.project.lastActive ?? Infinity) - (b.project.lastActive ?? Infinity),
      name: (a, b) => a.project.name.localeCompare(b.project.name, s.lang),
    };
    return list.sort(compare[sort]);
  });
  const max = $derived(Math.max(1, ...rows.map((r) => sumSize(r.findings))));

  const selected = $derived(all.filter((f) => s.selected.has(f.id)));
  const summary = $derived(
    s.t.selectionProjects(
      selected.reduce((n, f) => n + f.targets.length, 0),
      s.projects.filter((p) => p.findings.some((f) => s.selected.has(f.id))).length,
    ),
  );

  function toItem(r: (typeof rows)[0]): GroupItem {
    return { key: r.project.path, title: r.project.name, subtitle: r.project.path, meta: s.t.age(ageInDays(r.project, s.now)), findings: r.findings };
  }

  function toggle(ids: number[], on: boolean) {
    for (const id of ids) s.overrides.set(id, on);
  }

  async function pick(path: string) {
    query = '';
    open.add(path);
    await tick();
    document.getElementById(`g-${path}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' });
  }
</script>

{#if s.projects.length === 0}
  <div class="empty">
    <h1>{s.t.nothingFound}</h1>
    <p class="muted">{s.t.nothingFoundHint}</p>
    <button class="button primary large" onclick={() => (s.phase = 'start')}>{s.t.changeFolders}</button>
  </div>
{:else}
  <div class="results">
    <aside><Core onpick={pick} /></aside>
    <section>
      <div class="tools">
        <input class="search" type="search" placeholder={s.t.search} aria-label={s.t.search} bind:value={query} />
        <div class="sort" role="group" aria-label={s.t.sortBy}>
          {#each ['size', 'age', 'name'] as const as key (key)}
            <button aria-pressed={sort === key} onclick={() => (sort = key)}>{s.t.sort[key]}</button>
          {/each}
        </div>
        <span class="grow"></span>
        <button class="link" onclick={() => (s.phase = 'start')}>{s.t.changeFolders}</button>
        <button class="button" onclick={() => s.scan()}>{s.t.rescan}</button>
      </div>
      <div class="kinds">
        {#each kinds as k (k.kind)}
          <button class="k-{k.kind}" aria-pressed={!s.hidden.has(k.kind)} onclick={() => s.toggleKind(k.kind)}>
            <span class="swatch"></span>{s.t.kind[k.kind]} <span class="muted">{s.size(k.size)}</span>
          </button>
        {/each}
        {#if s.report}
          <span class="muted stats" title={s.report.dirsDenied ? s.t.denied(s.number(s.report.dirsDenied)) : undefined}>
            {s.t.scanSummary(s.number(s.report.dirsVisited), s.number(Math.round(s.report.elapsedMs / 100) / 10))}
          </span>
        {/if}
      </div>
      <ul class="list scroll">
        {#each rows as r (r.project.path)}
          <Group item={toItem(r)} {max} open={open.has(r.project.path)} selected={s.selected} ontoggle={toggle}
            onopen={() => open.delete(r.project.path) || open.add(r.project.path)} onexclude={() => s.excludeProject(r.project)} />
        {:else}
          <li class="none muted">{s.t.noMatch}</li>
        {/each}
      </ul>
    </section>
  </div>
  <SelectionBar bytes={sumSize(selected)} summary={selected.length ? summary : ''} onclean={() => onclean(selected)}>
    {#if s.overrides.size > 0}<button class="link" onclick={() => s.overrides.clear()}>{s.t.resetSelection}</button>{/if}
  </SelectionBar>
{/if}

<style>
  :global(main) { display: flex; flex-direction: column; }
  .results { flex: 1; min-height: 0; display: grid; grid-template-columns: 308px minmax(0, 1fr); }
  aside { background: var(--ground); border-right: 1px solid var(--line); min-height: 0; }
  section { display: flex; flex-direction: column; min-height: 0; }
  .tools { display: flex; align-items: center; gap: 14px; padding: 14px 20px 10px; }
  .grow { flex: 1; }
  .search { flex: 0 1 210px; min-width: 90px; padding: 6px 11px; border: 1px solid var(--line); border-radius: 7px; background: var(--raised); user-select: text; }
  .sort { display: flex; flex: none; gap: 2px; }
  .sort button { border: 0; background: none; padding: 5px 9px; border-radius: 6px; color: var(--muted); }
  .sort button[aria-pressed='true'] { background: var(--ground); color: var(--ink); font-weight: 560; }
  .kinds { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 18px; padding: 0 20px 12px; border-bottom: 1px solid var(--line); }
  .kinds button { display: inline-flex; align-items: center; gap: 7px; border: 0; background: none; padding: 2px 0; }
  .kinds button[aria-pressed='false'] { text-decoration: line-through; color: var(--muted); }
  .kinds button[aria-pressed='false'] .swatch { background: none; box-shadow: inset 0 0 0 2px var(--c); }
  .stats { margin-left: auto; font-size: 13px; }
  .list { flex: 1; min-height: 0; container-type: inline-size; }
  .tools .link { white-space: nowrap; }
  .none { padding: 28px 20px; }
  .empty { margin: auto; text-align: center; display: grid; gap: 12px; justify-items: center; }
  .empty .button { margin-top: 10px; }
</style>
