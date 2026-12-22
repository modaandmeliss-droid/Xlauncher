<script>
  import { t } from './i18n.svelte.js';
  import { app } from './state.svelte.js';
  import { phaseOf, percent, stageText } from './stage.svelte.js';
  import logo from '../assets/logo3d.png';

  const launching = $derived(phaseOf() === 'preparing' || phaseOf() === 'loading');
  const label = $derived(phaseOf() === 'loading' ? t('stageLaunch') : stageText());
  const fill = $derived(app.progress.stage === 'download' ? percent() : 0);
</script>

{#if launching}
  <section class="splash" aria-live="polite">
    <div class="pill">
      <span>{label}</span>
      <i style:width="{fill}%"></i>
    </div>
    <img src={logo} alt="XLauncher" width="300" height="300" />
  </section>
{/if}

<style>
  .splash {
    position: absolute;
    inset: 0;
    z-index: 4;
    display: grid;
    place-items: center;
    background: linear-gradient(
      180deg,
      color-mix(in srgb, var(--brand) 60%, #0c0c12) 0%,
      color-mix(in srgb, var(--brand) 26%, #14151b) 48%,
      #1a1c23 100%
    );
  }
  .pill {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    width: min(420px, 62%);
    padding: 9px 18px 11px;
    background: rgba(10, 10, 14, 0.72);
    border-radius: 0 0 14px 14px;
    text-align: center;
    font-weight: 600;
    font-size: 13px;
    overflow: hidden;
  }
  .pill i {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 3px;
    background: var(--brand);
    transition: width 0.25s linear;
  }
  img {
    width: min(300px, 46%);
    height: auto;
    filter: drop-shadow(0 22px 40px rgba(0, 0, 0, 0.45));
  }
</style>
