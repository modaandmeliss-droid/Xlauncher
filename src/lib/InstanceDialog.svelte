<script>
  import { untrack } from 'svelte';
  import { app } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { apply, call } from './actions.svelte.js';
  import { BLOCKS, blockUrl } from './blocks.js';
  import Icon from './Icon.svelte';

  let { mode, id = null, onclose } = $props();

  const old = untrack(() => app.instances.find((i) => mode === 'edit' && i.id === id));
  const loaders = [['vanilla', 'Vanilla'], ['forge', 'Forge'], ['fabric', 'Fabric'], ['neoforge', 'NeoForge'], ['optifine', 'OptiFine']];
  let name = $state(old?.name ?? '');
  let version = $state(old?.mc_version ?? '1.21.11');
  let loader = $state(old?.loader ?? 'fabric');
  let loaderVersion = $state(old?.loader_version ?? '');
  let icon = $state(old?.icon ?? BLOCKS[0]);
  let ram = $state(old?.ram_mb ?? 0);
  let path = $state(old?.path ?? null);
  let width = $state(old?.resolution?.[0] ?? null);
  let height = $state(old?.resolution?.[1] ?? null);
  let options = $state({ java: '', jvmArgs: '', visibility: 'minimize', noSkins: false, optifine: null, ...old?.options });
  options.visibility ||= 'minimize';
  let versions = $state([version]);
  let builds = $state([]);
  let picking = $state(false);
  let busy = $state(false);

  const maxRam = Math.max(2048, Math.floor((app.total_ram_mb * 0.75) / 256) * 256);
  const rams = Array.from({ length: Math.floor(maxRam / 1024) }, (_, i) => (i + 1) * 1024);

  call('list_versions', undefined, { quiet: true }).then((v) => (versions = v)).catch(() => {});

  $effect(() => {
    const args = { loader, mc: version };
    builds = [];
    call('loader_versions', args, { quiet: true })
      .then((v) => {
        if (args.loader === loader && args.mc === version) builds = v;
      })
      .catch(() => {});
  });

  const autoName = () => `${version} ${loaders.find(([key]) => key === loader)[1]}`;

  async function chooseFolder() {
    path = (await call('pick_folder')) ?? path;
  }
  async function chooseFile(key) {
    options[key] = (await call('pick_file')) ?? options[key];
  }
  function nativeSize() {
    width = Math.round(screen.width * devicePixelRatio);
    height = Math.round(screen.height * devicePixelRatio);
  }

  async function submit() {
    busy = true;
    const shared = {
      name: name.trim() || autoName(),
      mcVersion: version,
      loader,
      loaderVersion: loaderVersion || null,
      icon,
      ramMb: ram || null,
      path,
      resolution: width && height ? [width, height] : null,
      options: { ...options, java: options.java ?? '' },
    };
    try {
      apply(await (old ? call('update_instance', { id: old.id, ...shared }) : call('create_instance', shared)));
      onclose();
    } finally {
      busy = false;
    }
  }
</script>

<div class="screen" role="dialog" aria-modal="true" aria-label={old ? t('editInstance') : t('newInstance')}>
  <header>
    <button class="back" title={t('back')} aria-label={t('back')} onclick={onclose}><Icon name="back" size={24} /></button>
    <h2>{old ? t('editInstance') : t('newInstance')}</h2>
  </header>

  <div class="body">
    <div class="column">
      <button class="cube" aria-label={t('icon')} onclick={() => (picking = !picking)}><img src={blockUrl(icon)} alt="" /></button>
      {#if picking}
        <div class="grid">
          {#each BLOCKS as b}
            <button class:on={icon === b} onclick={() => ((icon = b), (picking = false))}><img src={blockUrl(b)} alt={b} /></button>
          {/each}
        </div>
      {/if}

      <label><b>{t('name')}</b><input bind:value={name} maxlength="32" placeholder={autoName()} /></label>

      <b>{t('version')}</b>
      <div class="row">
        {#each loaders as [key, label]}
          <button class="pill" class:on={loader === key} onclick={() => ((loader = key), (loaderVersion = ''))}>{label}</button>
        {/each}
      </div>
      <div class="row">
        <select bind:value={version} onchange={() => (loaderVersion = '')}>
          {#each versions as v}<option value={v}>{v}</option>{/each}
        </select>
        {#if loader !== 'vanilla' && loader !== 'optifine'}
          <select bind:value={loaderVersion}>
            <option value="">{t('latest')}</option>
            {#if loaderVersion && !builds.includes(loaderVersion)}<option value={loaderVersion}>{loaderVersion}</option>{/if}
            {#each builds as v}<option value={v}>{v}</option>{/each}
          </select>
        {/if}
      </div>

      {#if loader === 'optifine' || loader === 'forge'}
        <b>OptiFine</b>
        <div class="row">
          <input readonly value={options.optifine ?? ''} placeholder="OptiFine_….jar" />
          <button class="ghost" onclick={() => chooseFile('optifine')}><Icon name="folder" size={18} /></button>
          {#if options.optifine}<button class="ghost" onclick={() => (options.optifine = null)}>{t('reset')}</button>{/if}
        </div>
      {/if}

      <b>{t('gameFolder')}</b>
      <input readonly value={path ?? ''} placeholder={t('defaultFolder')} />
      <div class="row">
        <button class="ghost" onclick={chooseFolder}>{t('changeFolder')}</button>
        {#if path}<button class="ghost" onclick={() => (path = null)}>{t('reset')}</button>{/if}
      </div>

      <details>
        <summary>{t('more')}</summary>
        <div class="column">
          <b>{t('resolution')}</b>
          <div class="row">
            <input type="number" bind:value={width} placeholder="854" />
            <input type="number" bind:value={height} placeholder="480" />
            <button class="ghost" onclick={nativeSize}>{t('nativeSize')}</button>
          </div>
          <label><b>{t('memory')}</b>
            <select bind:value={ram}>
              <option value={0}>{t('auto')} ({(app.settings.ram_mb / 1024).toFixed(1)} {t('gb')})</option>
              {#if ram && !rams.includes(ram)}<option value={ram}>{(ram / 1024).toFixed(2)} {t('gb')}</option>{/if}
              {#each rams as r}<option value={r}>{r / 1024} {t('gb')}</option>{/each}
            </select>
          </label>
          <label class="check"><input type="checkbox" bind:checked={options.noSkins} />{t('noSkins')}</label>
          <label><b>{t('visibility')}</b>
            <select bind:value={options.visibility}>
              <option value="minimize">{t('visMinimize')}</option>
              <option value="hide">{t('visHide')}</option>
              <option value="keep">{t('visKeep')}</option>
            </select>
          </label>
          <b>{t('javaPath')}</b>
          <div class="row">
            <input bind:value={options.java} placeholder={t('auto')} />
            <button class="ghost" onclick={() => chooseFile('java')}><Icon name="folder" size={18} /></button>
          </div>
          <label><b>{t('extraJvm')}</b><input bind:value={options.jvmArgs} spellcheck="false" /></label>
        </div>
      </details>
    </div>
  </div>

  <footer><button class="primary" disabled={busy} onclick={submit}>{old ? t('save') : t('create')}</button></footer>
</div>

<style>
  .screen { position: fixed; inset: 44px 0 0; z-index: 40; background: var(--bg); display: grid; grid-template-rows: auto 1fr auto; }
  header { position: relative; text-align: center; padding: 18px; }
  .back { position: absolute; left: 20px; top: 12px; width: 40px; height: 40px; border-radius: var(--r-sm); display: grid; place-items: center; }
  .back:hover { background: var(--raise); }
  .body { overflow-y: auto; min-height: 0; }
  .column { display: flex; flex-direction: column; gap: 10px; width: min(440px, 92%); margin: 0 auto; padding-bottom: 16px; }
  .column label { display: flex; flex-direction: column; gap: 8px; }
  .column label.check { flex-direction: row; align-items: center; }
  .row { display: flex; gap: 6px; flex-wrap: wrap; }
  .row input, .row select { flex: 1; min-width: 0; }
  .pill { flex: 1; padding: 8px; border: 1px solid transparent; border-radius: var(--r-sm); color: var(--mute); }
  .pill.on { border-color: var(--brand); color: var(--text); }
  .cube { align-self: center; }
  .cube img { width: 52px; }
  .grid { display: flex; flex-wrap: wrap; gap: 6px; justify-content: center; }
  .grid button { padding: 5px; border-radius: 8px; }
  .grid button.on { background: var(--raise); }
  .grid img { width: 30px; }
  summary { cursor: pointer; font-weight: 700; padding: 10px 0; border-top: 1px solid var(--line); }
  footer { display: flex; justify-content: flex-end; padding: 14px 24px; border-top: 1px solid var(--line); }
</style>
