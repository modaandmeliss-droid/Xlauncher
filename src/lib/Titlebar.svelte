<script>
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Icon from './Icon.svelte';
  import { t } from './i18n.svelte.js';
  import { update, updateText, installUpdate } from './update.svelte.js';
  import logo from '../assets/logo3d.png';

  const win = getCurrentWindow();
</script>

<header class="bar" data-tauri-drag-region>
  <span class="title"><img src={logo} alt="" width="18" height="18" />XLauncher</span>
  <div class="controls">
    {#if update.version}
      <button class="update" disabled={update.busy} onclick={installUpdate}>
        {update.busy ? updateText().busy : `${updateText().install} ${update.version}`}
      </button>
    {/if}
    <button title={t('minimize')} onclick={() => win.minimize()}><Icon name="min" size={16} /></button>
    <button title={t('maximize')} onclick={() => win.toggleMaximize()}><Icon name="max" size={14} /></button>
    <button class="close" title={t('close')} onclick={() => win.close()}><Icon name="close" size={16} /></button>
  </div>
</header>

<style>
  .bar {
    height: 44px;
    padding: 0 8px 0 18px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .title { font-size: 13px; font-weight: 600; color: var(--text); pointer-events: none; display: flex; align-items: center; gap: 8px; }
  .title img { object-fit: contain; }
  .controls { display: flex; gap: 2px; }
  .controls button {
    width: 40px;
    height: 30px;
    border-radius: 8px;
    color: var(--mute);
    display: grid;
    place-items: center;
  }
  .controls button:hover { background: rgba(255, 255, 255, 0.08); color: var(--text); }
  .controls .update { width: auto; margin-right: 10px; padding: 0 12px; background: var(--brand); color: var(--brand-ink); font-size: 12.5px; font-weight: 700; }
  .controls .update:hover { background: var(--brand); color: var(--brand-ink); filter: brightness(1.1); }
  .controls .close:hover { background: var(--danger); color: #fff; }
</style>
