<script lang="ts">
  import { api } from '../lib/api';
  import { store as s } from '../lib/store.svelte';
  import type { Finding } from '../lib/types';
  import CopyCommand from './CopyCommand.svelte';

  let { finding, checked, onchange }: { finding: Finding; checked: boolean; onchange: (on: boolean) => void } = $props();

  const rule = $derived(s.rule(finding.rule));
  const title = $derived(s.text(rule?.title));
  const first = $derived(finding.targets[0]);
  const reasons = $derived(
    finding.reasons.map((r) => (r.code === 'ruleNote' ? s.text(rule?.review) : s.t.reason(r))).filter(Boolean),
  );
  const official = $derived(rule?.official?.replace('{label}', finding.label.replace(/\.avd$/, '')));
  let showAll = $state(false);
</script>

<li class="finding">
  <input type="checkbox" aria-label="{title} {finding.label}" {checked} disabled={finding.safety === 'protected'}
    onchange={(e) => onchange(e.currentTarget.checked)} />
  <span class="swatch k-{finding.kind}" title={s.t.kind[finding.kind]}></span>
  <div class="text">
    <div class="line">
      <strong>{finding.label || title}</strong>
      {#if finding.label}<span class="muted">{title}</span>{/if}
      {#if finding.targets.length > 1}
        <button class="link small" aria-expanded={showAll} onclick={() => (showAll = !showAll)}>{s.t.copies(finding.targets.length - 1)}</button>
      {/if}
    </div>
    {#each reasons as reason (reason)}<p class="reason">{reason}</p>{/each}
    {#if s.text(rule?.note)}<p class="muted small">{s.text(rule?.note)}</p>{/if}
    {#if finding.shared > 0}<p class="muted small">{s.t.sharedNote(s.size(finding.shared))}</p>{/if}
    {#if finding.rebuild && finding.safety !== 'protected'}
      <p class="muted small">{s.t.restoreWith} <CopyCommand command={finding.rebuild} /></p>
    {/if}
    {#if official}<p class="muted small">{s.t.officialCommand} <CopyCommand command={official} /></p>{/if}
    {#if showAll || (finding.source === 'global' && first)}
      <ul class="paths">
        {#each finding.targets as t (t.path)}
          <li>
            <button class="link path" title={s.t.reveal} onclick={() => api.reveal(t.path)}>{t.path}</button>
            {#if finding.targets.length > 1}<span class="muted small">{s.size(t.size)}</span>{/if}
          </li>
        {/each}
      </ul>
    {:else if first}
      <button class="link small muted" onclick={() => api.reveal(first.path)}>{s.t.reveal}</button>
    {/if}
  </div>
  <span class="safety {finding.safety}">
    <svg viewBox="0 0 12 12" aria-hidden="true">
      {#if finding.safety === 'safe'}<path d="M2.5 6.3 5 8.7l4.6-5.2" />
      {:else if finding.safety === 'review'}<path d="M6 2.2v4.6M6 9.4v.1" />
      {:else}<path d="M3 5.6h6v4H3zM4.2 5.4V4a1.8 1.8 0 0 1 3.6 0v1.4" />{/if}
    </svg>
    {s.t.safety[finding.safety]}
  </span>
  <span class="size">{s.size(finding.size)}</span>
</li>

<style>
  .finding { display: grid; grid-template-columns: 17px 11px minmax(0, 1fr) 96px 76px; gap: 12px; padding: 10px 0; align-items: start; }
  .finding:not(:first-child) { border-top: 1px solid var(--line); }
  .swatch { margin-top: 3px; }
  .line { display: flex; flex-wrap: wrap; gap: 2px 10px; align-items: baseline; }
  strong { font-weight: 560; overflow-wrap: anywhere; }
  .small { font-size: 13px; }
  .reason { font-size: 13px; font-weight: 520; overflow-wrap: anywhere; }
  .text { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; }
  .paths { display: flex; flex-direction: column; gap: 3px; max-height: 190px; overflow-y: auto; padding: 4px 8px 0 0; }
  .paths li { display: flex; gap: 10px; align-items: baseline; }
  .path { font-size: 13px; text-align: left; cursor: pointer; }
  .safety { display: inline-flex; align-items: center; justify-content: flex-end; gap: 5px; font-size: 13px; color: var(--muted); }
  .safety.review, .safety.protected { color: var(--ink); font-weight: 560; }
  .safety svg { width: 12px; height: 12px; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }
  .size { text-align: right; }
</style>
