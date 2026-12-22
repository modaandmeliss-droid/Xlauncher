<script>
  import { app } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { call } from './actions.svelte.js';

  let purge = $state(false);
  let armed = $state(false);
  const close = () => (app.dialog = null);
  const remove = () => (armed ? call('uninstall', { purge }) : (armed = true));
</script>

<div class="scrim" role="presentation" onclick={close}></div>
<div class="dialog" role="dialog" aria-modal="true" aria-label={t('debug')}>
  <h2>{t('debug')}</h2>
  <label class="check">
    <input type="checkbox" bind:checked={purge} />
    <span>{t('purge')}</span>
  </label>
  <footer>
    <button class="ghost" onclick={close}>{t('cancel')}</button>
    <button class="ghost danger" onclick={remove}>{armed ? t('sure') : t('uninstall')}</button>
  </footer>
</div>

<style>
  .dialog .check { display: flex; gap: 10px; align-items: flex-start; }
</style>
