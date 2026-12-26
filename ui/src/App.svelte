<script lang="ts">
  import { onMount } from 'svelte';
  import Caches from './views/Caches.svelte';
  import CleanDialog from './views/CleanDialog.svelte';
  import History from './views/History.svelte';
  import Results from './views/Results.svelte';
  import Scanning from './views/Scanning.svelte';
  import SettingsView from './views/Settings.svelte';
  import Start from './views/Start.svelte';
  import { store, type View } from './lib/store.svelte';
  import type { Finding } from './lib/types';

  const s = store;
  const views: View[] = ['projects', 'caches', 'history', 'settings'];
  let failure = $state<string | null>(null);
  let cleaning = $state.raw<Finding[] | null>(null);
  let systemDark = $state(matchMedia('(prefers-color-scheme: dark)').matches);

  onMount(() => {
    s.load().catch((e) => (failure = String(e)));
    const query = matchMedia('(prefers-color-scheme: dark)');
    const update = () => (systemDark = query.matches);
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  });

  $effect(() => {
    document.documentElement.dataset.theme = s.settings.theme ?? (systemDark ? 'dark' : 'light');
    document.documentElement.lang = s.lang;
  });

  function open(view: View) {
    s.view = view;
    if (view === 'caches' && s.caches === null && s.phase !== 'scanning') void s.scanCaches();
  }
</script>

{#if failure}
  <p class="failure">{failure}</p>
{:else if s.boot}
  <div class="shell">
    <header>
      <nav aria-label="RepoDust">
        {#each views as view (view)}
          <button class={{ active: s.view === view }} aria-current={s.view === view ? 'page' : undefined} onclick={() => open(view)}>
            {s.t.nav[view]}
          </button>
        {/each}
      </nav>
      <ul class="disks">
        {#each s.disks as disk (disk.mount)}
          <li>
            <span class="gauge" aria-hidden="true"><span style:width="{(1 - disk.free / disk.total) * 100}%"></span></span>
            {s.t.diskFree(disk.mount.replace(/\\$/, ''), s.size(disk.free))}
          </li>
        {/each}
      </ul>
    </header>

    {#if s.notice}
      <div class="notice" role="status">
        <span>{s.notice}</span>
        <button class="link" onclick={() => (s.notice = null)}>{s.t.close}</button>
      </div>
    {/if}

    <main>
      {#if s.view === 'projects'}
        {#if s.phase === 'start'}<Start />
        {:else if s.phase === 'scanning'}<Scanning />
        {:else}<Results onclean={(f) => (cleaning = f)} />{/if}
      {:else if s.view === 'caches'}<Caches onclean={(f) => (cleaning = f)} />
      {:else if s.view === 'history'}<History />
      {:else}<SettingsView />{/if}
    </main>
  </div>
  {#if cleaning}<CleanDialog findings={cleaning} onclose={() => (cleaning = null)} />{/if}
{/if}

<style>
  .shell { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 24px; padding: 0 20px 0 12px; height: 50px; flex: none; }
  nav { display: flex; gap: 2px; }
  nav button { border: 0; background: none; padding: 7px 12px; border-radius: 7px; color: var(--muted); font-weight: 540; }
  nav button:hover { color: var(--ink); }
  nav button.active { color: var(--ink); background: var(--panel); }
  .disks { display: flex; gap: 20px; font-size: 13px; color: var(--muted); white-space: nowrap; overflow: hidden; }
  .disks li { display: flex; align-items: center; gap: 7px; }
  .gauge { width: 34px; height: 5px; border-radius: 3px; background: var(--line); overflow: hidden; }
  .gauge span { display: block; height: 100%; background: var(--muted); }
  .notice { display: flex; justify-content: space-between; gap: 16px; margin: 0 12px 8px; padding: 8px 14px; background: var(--raised); border: 1px solid var(--line); border-radius: 8px; }
  main { flex: 1; min-height: 0; background: var(--panel); border-top: 1px solid var(--line); }
  .failure { padding: 40px; user-select: text; }
</style>
