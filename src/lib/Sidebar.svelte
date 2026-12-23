<script>
  import { app, account } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { apply, call } from './actions.svelte.js';
  import { blockUrl } from './blocks.js';
  import Icon from './Icon.svelte';
  import SkinCube from './SkinCube.svelte';
  import PlayButton from './PlayButton.svelte';

  let menuFor = $state(null);
  let menuPos = $state({ left: 0, top: 0 });
  const acc = $derived(account());
  const menuInstance = $derived(app.instances.find((i) => i.id === menuFor));

  function toggleMenu(event, id) {
    if (menuFor === id) {
      menuFor = null;
      return;
    }
    const r = event.currentTarget.getBoundingClientRect();
    const height = 150;
    menuPos = { left: Math.max(8, r.right - 220), top: r.bottom + 6 + height > innerHeight ? r.top - height - 6 : r.bottom + 6 };
    menuFor = id;
  }

  function openFolder(id) {
    menuFor = null;
    call('open_folder', { instanceId: id, sub: '' });
  }

  async function pick(id) {
    menuFor = null;
    app.view = 'mods';
    if (id !== app.selected_instance) apply(await call('select_instance', { id }));
  }
  function edit(id) {
    menuFor = null;
    app.dialog = { type: 'instance', mode: 'edit', id };
  }
  async function remove(i) {
    menuFor = null;
    if (!confirm(t('confirmDelete'))) return;
    apply(await call('delete_instance', { id: i.id }));
  }
</script>

<aside class="side">
  <button class="profile" onclick={() => (app.dialog = { type: 'profile' })} title={t('profile')}>
    <SkinCube src={app.skin} size={28} />
    <span class="who">
      <span>{t('loggedAs')}</span>
      <b class="nick">{acc?.name ?? t('nick')}</b>
    </span>
  </button>

  <nav>
    <button class="item" onclick={() => (app.view = 'settings')}>
      <Icon name="gear" size={18} solid />{t('launcherSettings')}
    </button>
    <button class="item" class:on={app.view === 'home'} onclick={() => ((app.view = 'home'), (app.homeTab = 'welcome'))}>
      <Icon name="home" size={18} />{t('home')}
    </button>
    <button class="item" class:on={app.view === 'mods'} onclick={() => (app.view = 'mods')}>
      <Icon name="puzzle" size={18} solid />{t('tabMods')}
    </button>
    <button class="item" class:on={app.view === 'utils'} onclick={() => (app.view = 'utils')}>
      <Icon name="bolt" size={18} solid />{t('utilities')}
    </button>
    <div class="head">
      <span><Icon name="archive" size={18} solid />{t('instanceManager')}</span>
      <button class="add" title={t('newInstance')} onclick={() => (app.dialog = { type: 'instance', mode: 'create' })}>
        <Icon name="plus" size={20} />
      </button>
    </div>
  </nav>

  <ul class="list">
    {#each app.instances as i (i.id)}
      <li class:on={i.id === app.selected_instance}>
        <button class="row" onclick={() => pick(i.id)}>
          <img src={blockUrl(i.icon)} alt="" width="22" height="22" />
          <span class="name">{i.name}</span>
        </button>
        {#if i.id === app.selected_instance}
          <button class="dots" aria-label={t('editInstance')} onclick={(e) => toggleMenu(e, i.id)}>
            <Icon name="dots" size={18} />
          </button>
        {/if}
      </li>
    {/each}
  </ul>

  {#if menuInstance}
    <button class="dismiss" aria-label={t('close')} onclick={() => (menuFor = null)}></button>
    <div class="menu" style:left="{menuPos.left}px" style:top="{menuPos.top}px">
      <button onclick={() => edit(menuInstance.id)}><Icon name="pencil" size={16} />{t('edit')}</button>
      <button onclick={() => openFolder(menuInstance.id)}>
        <Icon name="folder" size={16} />{t('openInstance')}
      </button>
      {#if app.instances.length > 1}
        <button class="danger" onclick={() => remove(menuInstance)}><Icon name="trash" size={16} />{t('deleteInstance')}</button>
      {/if}
    </div>
  {/if}

  <div class="foot">
    <PlayButton />
  </div>
</aside>

<style>
  .side { background: var(--side); display: flex; flex-direction: column; min-height: 0; position: relative; }
  .profile { display: flex; align-items: center; gap: 8px; margin: 8px 4px; padding: 2px 8px; border-radius: 6px; text-align: left; }
  .profile:hover { background: var(--nav-hover); }
  .who { display: grid; min-width: 0; line-height: 1.3; color: var(--mute); font-size: 14px; }
  .nick { color: var(--text); font-size: 17px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  nav { display: grid; gap: 3px; padding: 0 4px 3px; }
  .item, .head { height: 32px; font-size: 13px; color: var(--mute); border-radius: 4px; white-space: nowrap; }
  .item { display: flex; align-items: center; gap: 6px; padding: 0 8px 0 12px; text-align: left; }
  .item:hover { background: var(--nav-hover); color: var(--text); }
  .item.on { background: var(--nav-on); color: var(--text); box-shadow: inset 3px 0 0 var(--brand); }

  .head { display: flex; align-items: center; justify-content: space-between; padding: 0 0 0 12px; }
  .head span { display: flex; align-items: center; gap: 6px; }
  .add { width: 30px; height: 30px; border-radius: 4px; display: grid; place-items: center; }
  .add:hover { background: var(--nav-hover); color: var(--text); }

  .list { list-style: none; margin: 0; padding: 0 4px; flex: 1; overflow-y: auto; min-height: 0; background: repeating-linear-gradient(var(--stripe) 0 32px, transparent 32px 64px) local; background-clip: content-box; }
  li { display: flex; align-items: center; height: 32px; color: var(--mute); }
  li:hover { background: var(--nav-hover); color: var(--text); }
  li.on { background: var(--brand); color: #0a0a0a; }
  .row { flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; gap: 6px; padding: 0 8px; text-align: left; }
  .row img { flex: none; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 15px; }
  .dots { width: 24px; height: 26px; margin-right: 6px; flex: none; border-radius: 4px; display: grid; place-items: center; background: var(--side); color: var(--mute); }
  .dots :global(svg) { stroke-width: 3.2; }
  .dots:hover { color: var(--text); }

  .dismiss { position: fixed; inset: 0; z-index: 30; cursor: default; }
  .menu { position: fixed; z-index: 31; width: 220px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); padding: 6px; display: grid; gap: 2px; box-shadow: 0 12px 32px rgba(0, 0, 0, 0.6); }
  .menu button { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border-radius: 8px; text-align: left; }
  .menu button:hover { background: var(--raise); }
  .menu .danger { color: var(--danger); }

  .foot { display: flex; padding: 12px 8px 8px; }
</style>
