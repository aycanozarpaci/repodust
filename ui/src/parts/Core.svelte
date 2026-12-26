<script lang="ts">
  import { store as s } from '../lib/store.svelte';
  import { ageAtY, boundary, buildLayers, cutY, stepAge, type Layer } from '../lib/strata';

  let { onpick }: { onpick: (path: string) => void } = $props();

  const LEFT = 88;
  const WIDTH = 158;
  /** How far the cut piece slides sideways, and the height of the cutting band. */
  const SHIFT = 20;
  const BLADE = 30;

  let box = $state<HTMLDivElement>();
  let boxHeight = $state(0);
  let drag = $state<{ y: number; moved: boolean } | null>(null);
  let hover = $state.raw<{ layer: Layer; y: number } | null>(null);

  const height = $derived(Math.max(0, boxHeight - BLADE - 8));
  const layers = $derived(buildLayers(s.projects, s.now, s.hidden, height));
  const cut = $derived(cutY(layers, s.settings.ageDays, height));
  const oldest = $derived(layers.at(-1)?.age ?? 0);
  const label = $derived(cut >= height ? s.t.cutNothing : s.t.cutLabel(s.t.olderThan(s.settings.ageDays)));

  // Side axis: only dates that do not collide with each other or with the cutting band are written.
  const ticks = $derived.by(() => {
    const out: { y: number; text: string }[] = [];
    let last = 8;
    for (const age of [7, 30, 90, 180, 365, 730, 1095]) {
      const at = cutY(layers, age, height);
      const y = at >= cut ? at + BLADE : at;
      if (at >= height || at < last + 22 || Math.abs(at - cut) < 26 || at > height - 30) continue;
      out.push({ y, text: s.t.age(age) });
      last = at;
    }
    return out;
  });

  function edge(i: number): string[] {
    const thin = Math.min(layers[i]?.h ?? 99, layers[i - 1]?.h ?? 99);
    const amplitude = i === 0 || i === layers.length ? 0 : Math.min(3.5, thin * 0.22);
    const y = layers[i]?.y ?? height;
    return Array.from({ length: 21 }, (_, n) => {
      const x = (n / 20) * WIDTH;
      return `${x.toFixed(1)} ${(y + boundary(i, x, amplitude)).toFixed(2)}`;
    });
  }

  const shapes = $derived.by(() => {
    const edges = layers.map((_, i) => edge(i)).concat(layers.length ? [edge(layers.length)] : []);
    return layers.map((layer, i) => ({
      layer,
      path: `M${edges[i]!.join('L')}L${[...edges[i + 1]!].reverse().join('L')}Z`,
    }));
  });

  function setAge(days: number) {
    s.settings.ageDays = days;
  }

  function toCore(clientY: number): number {
    const y = clientY - box!.getBoundingClientRect().top;
    return y > cut + BLADE / 2 ? y - BLADE : y;
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { y: e.clientY, moved: false };
    box!.setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    if (!drag.moved && Math.abs(e.clientY - drag.y) < 4) return;
    drag.moved = true;
    hover = null;
    setAge(ageAtY(layers, toCore(e.clientY), height));
  }

  function up(e: PointerEvent) {
    if (!drag) return;
    const { moved } = drag;
    drag = null;
    if (moved) return void s.save();
    const y = toCore(e.clientY);
    const layer = layers.find((l) => y >= l.y && y < l.y + l.h);
    if (layer) onpick(layer.project.path);
  }

  function key(e: KeyboardEvent) {
    const steps: Record<string, () => number> = {
      ArrowDown: () => stepAge(layers, s.settings.ageDays, 1),
      ArrowUp: () => stepAge(layers, s.settings.ageDays, -1),
      Home: () => 0,
      End: () => oldest + 1,
    };
    const next = steps[e.key];
    if (!next) return;
    e.preventDefault();
    setAge(next());
    void s.save();
  }

  const isSelected = (layer: Layer) => layer.project.findings.some((f) => s.selected.has(f.id));
</script>

<div class="wrap">
  <!-- The band itself is a slider that also works with the keyboard; this container only follows the mouse. -->
  <div class={["core", { dragging: drag?.moved }]} role="presentation" bind:this={box} bind:clientHeight={boxHeight}
    onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)}>
    {#if height > 0}
      <svg width={LEFT + WIDTH + SHIFT + 6} height={boxHeight} aria-hidden="true">
        <defs>
          <linearGradient id="round">
            <stop offset="0" stop-color="#000" stop-opacity=".2" />
            <stop offset=".22" stop-color="#fff" stop-opacity=".1" />
            <stop offset=".6" stop-color="#fff" stop-opacity="0" />
            <stop offset="1" stop-color="#000" stop-opacity=".2" />
          </linearGradient>
        </defs>
        {#each shapes as { layer, path }, i (layer.project.path)}
          <g class={["layer", { off: !isSelected(layer) }]} role="presentation"
            style:transform="translate({LEFT + (layer.y >= cut ? SHIFT : 0)}px, {layer.y >= cut ? BLADE : 0}px)"
            onpointerenter={() => !drag && (hover = { layer, y: layer.y + layer.h / 2 + (layer.y >= cut ? BLADE : 0) })}
            onpointerleave={() => (hover = null)}>
            <clipPath id="layer-{i}"><path d={path} /></clipPath>
            <g clip-path="url(#layer-{i})">
              {#each layer.parts as p (p.kind)}
                <rect class="k-{p.kind}" x={p.x0 * WIDTH} y={layer.y - 4} width={(p.x1 - p.x0) * WIDTH} height={layer.h + 8} />
              {/each}
              <rect x="0" y={layer.y - 4} width={WIDTH} height={layer.h + 8} fill="url(#round)" />
            </g>
            <path class="seam" d={path} stroke-width={layer.h > 7 ? 2 : 1} />
          </g>
        {/each}
      </svg>
      <span class="tick" style:top="0">{s.t.today}</span>
      {#each ticks as tick (tick.text)}<span class="tick" style:top="{tick.y - 9}px">{tick.text}</span>{/each}
      {#if cut < height - 40}<span class="tick" style:top="{height + BLADE - 18}px">{s.t.oldest}</span>{/if}
      <div class="blade" role="slider" tabindex="0" aria-orientation="vertical" aria-label={s.t.cutAria} aria-valuemin="0"
        aria-valuemax={oldest + 1} aria-valuenow={Math.min(s.settings.ageDays, oldest + 1)} aria-valuetext={label}
        style:top="{cut}px" style:height="{BLADE}px" onkeydown={key}>
        <svg viewBox="0 0 10 14" aria-hidden="true"><path d="M2 5l3-3 3 3M2 9l3 3 3-3" /></svg>
        {label}
      </div>
      {#if hover}
        <div class="tip" style:top="{Math.min(Math.max(0, hover.y - 24), boxHeight - 60)}px">
          <strong>{hover.layer.project.name}</strong>
          <span>{s.size(hover.layer.size)}, {s.t.age(hover.layer.age)}</span>
        </div>
      {/if}
    {/if}
  </div>
  <p class="help">{s.t.cutHelp}</p>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 12px; height: 100%; padding: 20px 18px 16px; }
  .core { position: relative; flex: 1; min-height: 0; touch-action: none; cursor: ns-resize; }
  svg { display: block; overflow: visible; }
  .layer { transition: transform 170ms cubic-bezier(0.2, 0.8, 0.3, 1), opacity 120ms; }
  .layer.off { opacity: 0.36; }
  .layer:hover { opacity: 1; }
  .layer rect[class] { fill: var(--c); }
  .seam { fill: none; stroke: var(--ground); }
  .tick { position: absolute; left: 0; width: 82px; font-size: 12.5px; line-height: 18px; color: var(--muted); text-align: right; white-space: nowrap; pointer-events: none; }
  .blade {
    position: absolute; left: 0; width: 272px; display: flex; align-items: center; gap: 9px; padding: 0 12px;
    background: var(--ink); color: var(--panel); border-radius: 6px; font-weight: 580; font-size: 13.5px; transition: top 170ms cubic-bezier(0.2, 0.8, 0.3, 1);
  }
  .dragging .blade, .dragging .layer { transition-duration: 60ms; }
  .blade svg { width: 10px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  .tip {
    position: absolute; left: 276px; z-index: 5; display: flex; flex-direction: column; padding: 7px 12px; white-space: nowrap;
    background: var(--raised); border: 1px solid var(--line); border-radius: 7px; box-shadow: 0 6px 20px rgb(10 25 35 / 0.16); pointer-events: none;
  }
  .tip span { font-size: 13px; color: var(--muted); }
  .help { font-size: 13px; color: var(--muted); }
</style>
