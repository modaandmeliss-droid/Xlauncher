<script>
  import { t } from '../lib/i18n.svelte.js';
  import { monitor } from '../lib/monitor.svelte.js';
  import ram from '../assets/res-ram.png';
  import cpu from '../assets/res-cpu.png';
  import gpu from '../assets/res-gpu.png';

  const parts = [
    { key: 'ram', label: 'RAM', icon: ram },
    { key: 'cpu', label: 'CPU', icon: cpu },
    { key: 'gpu', label: 'GPU', icon: gpu },
  ];

  let mode = $state('icons');

  const show = (usage, key) => (usage?.[key] == null ? '—' : `${Math.round(usage[key])}%`);
  const line = (who, key) =>
    monitor.history
      .map((s, i) => (s[who]?.[key] == null ? null : `${(i * 300) / 59},${60 - s[who][key] * 0.6}`))
      .filter(Boolean)
      .join(' ');
</script>

<section class="page">
  <h1>{t('utilities')}</h1>
  <div class="row">
    <b>{t('monitor')}</b>
    <button class={mode === 'icons' ? 'primary' : 'ghost'} onclick={() => (mode = 'icons')}>{t('icons')}</button>
    <button class={mode === 'graph' ? 'primary' : 'ghost'} onclick={() => (mode = 'graph')}>{t('graph')}</button>
  </div>
  <p class="legend"><span class="game">● {t('game')}</span><span class="own">● {t('launcher')}</span></p>

  <div class={mode}>
    {#each parts as p}
      <div class="card">
        <img src={p.icon} alt={p.label} width="40" height="40" />
        <b>{p.label}</b>
        {#if mode === 'graph'}
          <svg viewBox="0 0 300 60" preserveAspectRatio="none" aria-hidden="true">
            <polyline class="game" points={line('game', p.key)} />
            <polyline class="own" points={line('launcher', p.key)} />
          </svg>
        {/if}
        <span class="game">{show(monitor.now?.game, p.key)}</span>
        <span class="own">{show(monitor.now?.launcher, p.key)}</span>
        {#if p.key === 'ram' && monitor.now}
          <small class="game">{monitor.now.game ? `${monitor.now.game.ram_mb} MB` : t('noGame')}</small>
          <small class="own">{monitor.now.launcher.ram_mb} MB</small>
        {/if}
      </div>
    {/each}
  </div>
</section>

<style>
  .page { height: 100%; overflow-y: auto; padding: 28px 40px; display: grid; gap: 16px; align-content: start; }
  h1 { font-size: 28px; font-weight: 800; }
  .row { display: flex; gap: 10px; align-items: center; }
  .legend { display: flex; gap: 18px; }
  .game { color: #eab308; stroke: #eab308; }
  .own { color: #3b82f6; stroke: #3b82f6; }
  .icons { display: flex; gap: 12px; flex-wrap: wrap; }
  .graph { display: grid; gap: 12px; }
  .card { display: grid; justify-items: center; gap: 4px; min-width: 130px; padding: 14px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); }
  .card span { font-size: 20px; font-weight: 800; }
  svg { width: 100%; height: 90px; }
  polyline { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
</style>
