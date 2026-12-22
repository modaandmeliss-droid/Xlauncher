<script>
  import { app, account } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { apply, call, refreshSkin } from './actions.svelte.js';
  import SkinCube from './SkinCube.svelte';

  let { onclose } = $props();
  const required = !app.selected_account;

  let nick = $state(account()?.name ?? '');
  let busy = $state(false);
  const valid = $derived(/^[A-Za-z0-9_]{3,16}$/.test(nick.trim()));

  async function save() {
    if (!valid || busy) return;
    busy = true;
    try {
      if (nick.trim() !== account()?.name) {
        apply(await call('set_profile', { name: nick }));
        await refreshSkin();
      }
      onclose();
    } finally {
      busy = false;
    }
  }

  async function openWardrobe() {
    if (!app.selected_account) {
      if (!valid) return;
      apply(await call('set_profile', { name: nick }));
      await refreshSkin();
    }
    app.dialog = { type: 'wardrobe' };
  }
</script>

<div class="scrim" role="presentation" onclick={() => !required && onclose()}></div>
<form class="dialog" role="dialog" aria-modal="true" aria-label={t('profile')} onsubmit={(e) => { e.preventDefault(); save(); }}>
  <h2>{required ? t('welcome') : t('profile')}</h2>
  {#if required}<p class="hint">{t('welcomeHint')}</p>{/if}

  <div class="preview">
    <SkinCube src={app.skin} size={64} />
    {#if app.cape}<span class="cape" style:background-image="url({app.cape})"></span>{/if}
  </div>

  <label>
    <span>{t('nick')}</span>
    <input bind:value={nick} maxlength="16" autocomplete="off" spellcheck="false" />
  </label>
  <p class="rule" class:bad={nick && !valid}>{t('nickRule')}</p>

  <div class="row">
    <button type="button" class="ghost" disabled={!valid && !app.selected_account} onclick={openWardrobe}>{t('wardrobe')}</button>
  </div>
  <p class="rule">{t('skinHint')}</p>

  <footer>
    {#if !required}<button type="button" class="ghost" onclick={onclose}>{t('cancel')}</button>{/if}
    <button class="primary" disabled={!valid || busy}>{t('save')}</button>
  </footer>
</form>

<style>
  .hint { color: var(--mute); }
  .preview { display: flex; gap: 32px; justify-content: center; align-items: center; height: 120px; background: var(--raise); border-radius: var(--r-md); }
  .rule { color: var(--mute); font-size: 12.5px; margin-top: -8px; }
  .rule.bad { color: var(--danger); }
  .cape { width: 50px; height: 80px; background-size: 320px auto; background-position: -5px -5px; image-rendering: pixelated; }
  .row { display: flex; gap: 10px; flex-wrap: wrap; }
</style>
