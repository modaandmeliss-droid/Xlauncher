<script>
  import { app } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { call, refreshSkin } from './actions.svelte.js';

  let kind = $state('skin');
  let items = $state([]);
  let busy = $state(false);

  async function load() {
    const wanted = kind;
    const found = await call('list_textures', { kind: wanted });
    if (wanted === kind) items = found;
  }

  async function run(cmd, args) {
    if (busy) return;
    busy = true;
    try {
      await call(cmd, args);
      await load();
      await refreshSkin();
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    kind;
    items = [];
    load();
  });
</script>

<div class="scrim" role="presentation" onclick={() => (app.dialog = { type: 'profile' })}></div>
<div class="dialog" role="dialog" aria-modal="true" aria-label={t('wardrobe')}>
  <h2>{t('wardrobe')}</h2>
  <div class="row">
    <button class={kind === 'skin' ? 'primary' : 'ghost'} onclick={() => (kind = 'skin')}>{t('skins')}</button>
    <button class={kind === 'cape' ? 'primary' : 'ghost'} onclick={() => (kind = 'cape')}>{t('capes')}</button>
  </div>
  <p class="note">{kind === 'cape' ? t('capeHint') : t('skinHint')}</p>

  <div class="grid">
    {#each items as item (item.id)}
      <div class="card" class:on={item.active}>
        <button class="pick" aria-pressed={item.active} disabled={busy} onclick={() => run('use_texture', { kind, id: item.id })}>
          <span class={kind} style:background-image="url({item.image})"></span>
        </button>
        <button class="del" disabled={busy} onclick={() => run('remove_texture', { kind, id: item.id })}>{t('remove')}</button>
      </div>
    {:else}
      <p class="note">{t('emptyWardrobe')}</p>
    {/each}
  </div>

  <div class="row">
    <button class="ghost" disabled={busy} onclick={() => run('add_texture', { kind })}>{t('addFile')}</button>
    <button class="ghost" disabled={busy} onclick={() => run('use_texture', { kind, id: null })}>{t('takeOff')}</button>
    <button class="ghost" onclick={() => (app.dialog = { type: 'profile' })}>{t('back')}</button>
  </div>
</div>

<style>
  .row { display: flex; gap: 10px; flex-wrap: wrap; }
  .note { color: var(--mute); font-size: 12.5px; }
  .grid { display: flex; flex-wrap: wrap; gap: 10px; max-height: 260px; overflow-y: auto; }
  .card { display: grid; justify-items: center; gap: 4px; padding: 8px; border: 2px solid var(--line); border-radius: 10px; }
  .card.on { border-color: var(--brand); }
  .pick span { display: block; background-repeat: no-repeat; image-rendering: pixelated; }
  .skin { width: 64px; height: 64px; background-size: 512px auto; background-position: -64px -64px; }
  .cape { width: 50px; height: 80px; background-size: 320px auto; background-position: -5px -5px; }
  .del { color: var(--mute); font-size: 12px; }
  .del:hover { color: var(--danger); }
</style>
