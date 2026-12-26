<script lang="ts" module>
  export interface GroupItem {
    key: string;
    title: string;
    subtitle: string;
    meta: string;
    path?: string;
    findings: import('../lib/types').Finding[];
  }
</script>

<script lang="ts">
  import { sumSize } from '../lib/selection';
  import { store as s } from '../lib/store.svelte';
  import { KINDS } from '../lib/strata';
  import FindingRow from './FindingRow.svelte';

  interface Props {
    item: GroupItem;
    /** Size of the largest group in the list; the bar is scaled to it. */
    max: number;
    open: boolean;
    selected: ReadonlySet<number>;
    ontoggle: (ids: number[], on: boolean) => void;
    onopen: () => void;
    onexclude?: () => void;
  }
  let { item, max, open, selected, ontoggle, onopen, onexclude }: Props = $props();

  const total = $derived(sumSize(item.findings));
  const selectable = $derived(item.findings.filter((f) => f.safety !== 'protected').map((f) => f.id));
  const count = $derived(selectable.filter((id) => selected.has(id)).length);
  // Visible on a collapsed row too: is there anything that needs a look or is off limits?
  const flag = $derived(
    selectable.length === 0 ? 'protected' : item.findings.some((f) => f.safety === 'review') ? 'review' : null,
  );
  const parts = $derived(
    KINDS.map((kind) => ({ kind, size: sumSize(item.findings.filter((f) => f.kind === kind)) })).filter((p) => p.size > 0),
  );
</script>

<li class={["group", { open }]} id="g-{item.key}">
  <div class="head">
    <input
      type="checkbox"
      aria-label={item.title}
      disabled={selectable.length === 0}
      checked={count > 0 && count === selectable.length}
      indeterminate={count > 0 && count < selectable.length}
      onchange={(e) => ontoggle(selectable, e.currentTarget.checked)}
    />
    <button class="toggle" aria-expanded={open} onclick={onopen}>
      <svg class="chevron" viewBox="0 0 10 10" aria-hidden="true"><path d="M3 1.5 6.8 5 3 8.5" /></svg>
      <span class="names">
        <span class="title">{item.title}{#if flag}<span class="flag">{s.t.safety[flag]}</span>{/if}</span>
        <span class="path">{item.subtitle}</span>
      </span>
      <span class="bar" aria-hidden="true">
        {#each parts as p (p.kind)}<span class="k-{p.kind}" style:width="{Math.max(1.5, (p.size / max) * 100)}%"></span>{/each}
      </span>
      <span class="meta">{item.meta}</span>
      <span class="size">{s.size(total)}</span>
    </button>
  </div>
  {#if open}
    <ul class="body">
      {#each item.findings as f (f.id)}
        <FindingRow finding={f} checked={selected.has(f.id)} onchange={(on) => ontoggle([f.id], on)} />
      {/each}
      {#if onexclude}<li class="foot"><button class="link" onclick={onexclude}>{s.t.exclude}</button></li>{/if}
    </ul>
  {/if}
</li>

<style>
  .group { border-bottom: 1px solid var(--line); scroll-margin-top: 8px; }
  .head { display: flex; align-items: center; gap: 12px; padding-left: 20px; }
  .head:hover, .open .head { background: var(--raised); }
  .toggle {
    flex: 1; min-width: 0; display: grid; grid-template-columns: 10px minmax(0, 1fr) 110px 96px 76px; align-items: center; gap: 12px;
    border: 0; background: none; text-align: left; padding: 9px 20px 9px 0;
  }
  @container (max-width: 620px) { .toggle { grid-template-columns: 10px minmax(0, 1fr) 60px 92px 70px; } }
  .chevron { width: 10px; height: 10px; fill: none; stroke: var(--muted); stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; transition: transform 120ms; }
  .open .chevron { transform: rotate(90deg); }
  .names { display: flex; flex-direction: column; min-width: 0; }
  .title { font-weight: 580; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .flag { margin-left: 9px; font-weight: 450; font-size: 13px; color: var(--muted); }
  .names .path { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: inherit; }
  .bar { display: flex; gap: 2px; height: 7px; }
  .bar span { background: var(--c); border-radius: 2px; }
  .meta { color: var(--muted); font-size: 13px; text-align: right; }
  .size { font-weight: 600; text-align: right; }
  .body { padding: 2px 20px 12px 49px; background: var(--raised); }
  .foot { padding-top: 10px; font-size: 13px; }
  .foot .link { color: var(--muted); }
</style>
