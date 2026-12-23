<script>
  import { app } from './state.svelte.js';
  import { phaseOf, percent } from './stage.svelte.js';
  import logo from '../assets/logo3d.png';

  const launching = $derived(phaseOf() === 'preparing');
  const fill = $derived(app.progress.stage === 'download' ? percent() : 0);
</script>

{#if launching}
  <section class="splash" aria-live="polite">
    <i class="bar" style:width="{fill}%"></i>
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
  .bar { position: absolute; left: 0; top: 0; height: 3px; background: var(--brand); transition: width 0.25s linear; }
  img {
    width: min(300px, 46%);
    height: auto;
    filter: drop-shadow(0 22px 40px rgba(0, 0, 0, 0.45));
  }
</style>
