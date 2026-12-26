<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { shortenPath } from '../lib/format';
  import { sumSize } from '../lib/selection';
  import { store as s } from '../lib/store.svelte';
  import type { CleanProgress, CleanResult, Finding, Mode } from '../lib/types';

  let { findings, onclose }: { findings: Finding[]; onclose: () => void } = $props();

  let dialog = $state<HTMLDialogElement>();
  let mode = $state<Mode>(s.settings.mode);
  let step = $state<'confirm' | 'running' | 'done'>('confirm');
  let progress = $state.raw<CleanProgress | null>(null);
  let result = $state.raw<CleanResult | null>(null);

  const total = $derived(sumSize(findings));
  const review = $derived(findings.filter((f) => f.safety === 'review'));
  const failed = $derived(result?.outcomes.filter((o) => o.status !== 'done' && o.status !== 'missing') ?? []);
  const freed = $derived(result?.outcomes.reduce((n, o) => n + o.freed, 0) ?? 0);

  onMount(() => dialog!.showModal());

  function why(f: Finding): string {
    const r = f.reasons[0];
    if (!r) return '';
    return r.code === 'ruleNote' ? s.text(s.rule(f.rule)?.review) : s.t.reason(r);
  }

  async function run() {
    step = 'running';
    if (mode !== s.settings.mode) s.setMode(mode);
    try {
      result = await api.clean(findings.map((f) => f.id), mode, (p) => (progress = p));
      s.applyCleaned(result);
      step = 'done';
    } catch (e) {
      s.notice = `${s.t.cleanFailed}: ${e}`;
      onclose();
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="clean-title" oncancel={(e) => step === 'running' && e.preventDefault()} onclose={onclose}>
  {#if step === 'confirm'}
    <h1 id="clean-title">{s.t.dialogTitle(s.size(total))}</h1>
    <fieldset>
      <legend class="hidden">{s.t.defaultMode}</legend>
      <label>
        <input type="radio" name="mode" value="trash" bind:group={mode} />
        <span><strong>{s.t.modeTrash}</strong><span class="muted">{s.t.modeTrashHint}</span></span>
      </label>
      <label>
        <input type="radio" name="mode" value="permanent" bind:group={mode} />
        <span><strong>{s.t.modePermanent}</strong><span class="muted">{s.t.modePermanentHint}</span></span>
      </label>
    </fieldset>
    {#if review.length}
      <p class="review-title">{s.t.dialogReview(review.length)}</p>
      <ul class="list scroll">
        {#each review as f (f.id)}
          <li><span class="path">{f.targets[0]?.path}</span><span>{why(f)}</span></li>
        {/each}
      </ul>
    {/if}
    <div class="actions">
      <button class="button large" onclick={() => dialog!.close()}>{s.t.cancel}</button>
      <button class="button primary large" onclick={run}>{mode === 'trash' ? s.t.modeTrash : s.t.modePermanent}</button>
    </div>
  {:else if step === 'running'}
    <h1 id="clean-title">{s.t.cleaning}</h1>
    <progress max={progress?.total ?? 1} value={progress?.done ?? 0}></progress>
    <p>{s.size(progress?.freed ?? 0)} <span class="muted">/ {s.size(total)}</span></p>
    <p class="path current">{shortenPath(progress?.current ?? '')}</p>
    <div class="actions"><button class="button large" onclick={() => api.cancel()}>{s.t.stop}</button></div>
  {:else if result}
    <h1 id="clean-title">
      {freed === 0 ? s.t.cleanedNothing : mode === 'trash' ? s.t.cleanedTrash(s.size(freed)) : s.t.cleanedPermanent(s.size(freed))}
    </h1>
    {#if mode === 'trash' && freed > 0}<p class="muted">{s.t.modeTrashHint}</p>{/if}
    {#if failed.length}
      <p class="review-title">{s.t.cleanedSome(failed.length)}</p>
      <ul class="list scroll">
        {#each failed as o (o.path)}
          <li><span class="path">{o.path}</span><span>{s.t.status(o.status, o.detail)}</span></li>
        {/each}
      </ul>
    {/if}
    <div class="actions"><button class="button primary large" onclick={() => dialog!.close()}>{s.t.close}</button></div>
  {/if}
</dialog>

<style>
  dialog { width: min(540px, 92vw); padding: 26px 28px 22px; border: 1px solid var(--line); border-radius: 14px; background: var(--panel); color: var(--ink); box-shadow: 0 24px 70px rgb(8 20 28 / 0.35); }
  dialog::backdrop { background: rgb(10 22 30 / 0.45); }
  fieldset { border: 0; margin: 18px 0 0; padding: 0; display: grid; gap: 12px; }
  label { display: flex; gap: 11px; cursor: pointer; }
  label span { display: flex; flex-direction: column; }
  label input { margin-top: 2px; }
  strong { font-weight: 580; }
  .hidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .review-title { margin-top: 20px; font-weight: 560; }
  .list { max-height: 210px; margin-top: 8px; border-top: 1px solid var(--line); }
  .list li { display: flex; flex-direction: column; padding: 8px 6px 8px 0; border-bottom: 1px solid var(--line); font-size: 13px; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 24px; }
  progress { appearance: none; width: 100%; height: 8px; margin: 18px 0 12px; border: 0; }
  progress::-webkit-progress-bar { background: var(--line); border-radius: 4px; }
  progress::-webkit-progress-value { background: var(--ink); border-radius: 4px; transition: width 160ms; }
  .current { min-height: 40px; font-size: 13px; }
</style>
