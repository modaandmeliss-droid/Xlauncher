<script>
  import { app, current } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { play, stopGame } from './actions.svelte.js';
  import { phaseOf, percent, stageText } from './stage.svelte.js';

  const inst = $derived(current());
  const phase = $derived(phaseOf());
  const fill = $derived(phase === 'preparing' && app.progress.stage === 'download' ? percent() : 0);
  const stage = $derived(stageText());
  const subtitle = $derived.by(() => {
    const { mc_version: mc, loader, loader_version: build } = inst ?? {};
    if (loader === 'fabric') return ['fabric-loader', build, mc].filter(Boolean).join('-');
    if (loader === 'forge') return [mc, 'forge', build].filter(Boolean).join('-');
    if (loader === 'neoforge') return ['neoforge', build ?? mc].join('-');
    if (loader === 'optifine') return `${mc}-OptiFine`;
    return mc;
  });
</script>

{#if inst}
  <div class="cta">
    {#if phase === 'running' || phase === 'loading'}
      <button class="play stop" onclick={stopGame}>
        {#if phase === 'loading'}<span class="line load"></span>{/if}
        <b>{t('stop')}</b>
      </button>
    {:else}
      <button class="play" disabled={phase === 'preparing'} onclick={play}>
        {#if phase === 'preparing'}<span class="line" style:width="{fill * 0.7}%"></span>{/if}
        <span class="inner">
          <b>{phase === 'preparing' ? stage : inst.ready ? t('play') : t('download')}</b>
          <small>{subtitle}</small>
        </span>
      </button>
    {/if}
  </div>
{/if}

<style>
  .cta { flex: 1; min-width: 0; }
  .play {
    position: relative;
    overflow: hidden;
    width: 100%;
    height: 52px;
    padding: 0 10px;
    border-radius: 6px;
    background: var(--brand);
    color: var(--brand-ink);
    display: grid;
    place-items: center;
    text-align: center;
  }
  .play:not(:disabled):hover { filter: brightness(1.1); }
  .play:disabled { opacity: 1; }
  .inner { position: relative; display: grid; max-width: 100%; }
  .play b { font-size: 18px; font-weight: 800; letter-spacing: 0.03em; line-height: 1.15; }
  .play small { font-size: 12px; font-weight: 500; line-height: 1.2; }
  .inner b, .inner small, .play.stop b, .play.stop small { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .line { position: absolute; left: 0; bottom: 0; height: 5px; background: rgba(255, 255, 255, 0.85); transition: width 0.2s linear; }
  .load { animation: load 40s cubic-bezier(0.1, 0.7, 0.3, 1) forwards; }
  @keyframes load { from { width: 70%; } to { width: 97%; } }
  .play.stop { background: var(--danger); color: #fff; }
</style>
