<script>
  import { listen } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import { app, current, toast } from '../lib/state.svelte.js';
  import { t } from '../lib/i18n.svelte.js';
  import { call } from '../lib/actions.svelte.js';
  import Icon from '../lib/Icon.svelte';
  import ProjectPage from '../lib/ProjectPage.svelte';

  const tabs = ['mod', 'shader', 'resourcepack', 'installed'];
  const tabLabel = { mod: 'tabMods', shader: 'tabShaders', resourcepack: 'tabPacks', installed: 'tabInstalled' };
  const placeholder = { mod: 'searchMods', shader: 'searchShaders', resourcepack: 'searchPacks' };
  const folders = { mod: 'mods', shader: 'shaderpacks', resourcepack: 'resourcepacks' };

  let tab = $state('mod');
  let installedKind = $state('mod');
  let query = $state('');
  let hits = $state([]);
  let total = $state(0);
  let loading = $state(false);
  let failed = $state('');
  let installedFiles = $state([]);
  let busy = $state(new Set());
  let pack = $state(null);
  let opened = $state(null);
  let active = $state(null);
  let percent = $state(null);
  let list;
  let queue = Promise.resolve();
  let ticket = 0;
  let next = 0;
  let debounce;

  const inst = $derived(current());
  const instanceId = $derived(inst.id);
  const kind = $derived(tab === 'installed' ? installedKind : tab);
  const modded = $derived(['fabric', 'forge', 'neoforge'].includes(inst.loader));
  const noLoader = $derived(tab === 'mod' && !modded);
  const installedIds = $derived(new Set(installedFiles.map((f) => f.project_id).filter(Boolean)));
  const compact = $derived(new Intl.NumberFormat(app.settings.language, { notation: 'compact' }));
  const target = $derived(`${inst.mc_version} · ${inst.loader}`);
  const listed = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    return installedFiles.filter((f) => `${f.title} ${f.file}`.toLowerCase().includes(needle));
  });
  const scope = $derived(`${inst.id}|${inst.mc_version}|${inst.loader}|${tab}|${installedKind}`);
  const packDone = $derived(pack !== null && !pack.missing.length);
  const packLabel = $derived(
    busy.has('pack') ? 'installing' : !packDone ? 'optimizePack' : pack.available ? 'optimizeDone' : 'optimizeNone',
  );

  $effect(() => {
    scope;
    opened = null;
    pack = null;
  });

  async function checkPack(instanceId) {
    const status = await call('optimization_status', { instanceId }, { quiet: true }).catch(() => null);
    if (instanceId === inst.id) pack = status;
  }

  function keepDetails(files) {
    const byFile = new Map(installedFiles.map((f) => [f.file, f]));
    const icons = new Map(installedFiles.filter((f) => f.project_id).map((f) => [f.project_id, f.icon]));
    return files.map((f) => {
      const old = byFile.get(f.file);
      return { ...f, title: old?.title ?? f.title, icon: old?.icon ?? icons.get(f.project_id) ?? null, update: old?.update ?? false };
    });
  }

  async function showInstalled(files) {
    const top = list?.scrollTop ?? 0;
    installedFiles = files;
    await tick();
    if (list) list.scrollTop = top;
  }

  async function loadInstalled() {
    const args = { kind, instanceId: inst.id };
    const same = () => args.kind === kind && args.instanceId === inst.id;
    const read = (cmd) => call(cmd, args, { quiet: true }).catch(() => null);
    const plain = await read('list_installed');
    if (!same()) return;
    if (plain) await showInstalled(keepDetails(plain));
    const rich = await read('enrich_installed');
    if (rich && same()) await showInstalled(rich);
    if (same() && tab === 'installed' && args.kind === 'mod' && inst.loader === 'fabric') await checkPack(args.instanceId);
  }
  const outdated = $derived(new Map(installedFiles.filter((f) => f.update).map((f) => [f.project_id, f])));
  const update = (f) => install({ project_id: f.project_id, title: f.title });

  function shuffled(list) {
    const out = [...list];
    for (let i = out.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [out[i], out[j]] = [out[j], out[i]];
    }
    return out;
  }

  function refresh() {
    if (tab === 'installed') return loadInstalled();
    const span = Math.min(total, query ? 100 : 1000);
    hits = [];
    search({ from: Math.floor(Math.random() * Math.max(1, span - 19)), mix: true });
  }

  function show(kindOfTab) {
    tab = kindOfTab;
    query = '';
  }

  async function search({ append = false, from = 0, mix = false } = {}) {
    const mine = ++ticket;
    if (tab === 'installed' || noLoader) {
      hits = [];
      total = 0;
      loading = false;
      failed = '';
      return;
    }
    loading = true;
    failed = '';
    const offset = append ? next : from;
    try {
      const res = await call(
        'search_projects',
        { kind, query, sort: 'relevance', offset, instanceId: inst.id },
        { quiet: true },
      );
      if (mine !== ticket) return;
      next = offset + res.hits.length;
      const page = mix ? shuffled(res.hits) : res.hits;
      const seen = new Set(append ? hits.map((h) => h.project_id) : []);
      const fresh = page.filter((h) => !seen.has(h.project_id));
      hits = append ? [...hits, ...fresh] : fresh;
      total = res.total_hits;
    } catch (e) {
      if (mine !== ticket) return;
      failed = String(e);
      if (!append) {
        hits = [];
        total = 0;
      }
    } finally {
      if (mine === ticket) loading = false;
    }
  }

  $effect(() => {
    kind;
    tab;
    inst.id;
    inst.mc_version;
    inst.loader;
    ticket++;
    hits = [];
    total = 0;
    failed = '';
    loading = tab !== 'installed';
  });

  $effect(() => {
    kind;
    const text = tab === 'installed' ? '' : query;
    inst.id;
    inst.mc_version;
    inst.loader;
    clearTimeout(debounce);
    debounce = setTimeout(() => {
      loadInstalled();
      search();
    }, text ? 300 : 0);
    return () => clearTimeout(debounce);
  });

  function onscroll(e) {
    const el = e.currentTarget;
    if (!loading && next < total && el.scrollTop + el.clientHeight > el.scrollHeight - 240) search({ append: true });
  }

  async function withBusy(key, work) {
    busy = new Set(busy).add(key);
    try {
      await work();
    } finally {
      const next = new Set(busy);
      next.delete(key);
      busy = next;
    }
  }

  onMount(() => {
    const unlisten = listen('progress', ({ payload }) => {
      if (active && payload.stage === 'mods' && payload.total) percent = Math.floor((payload.done * 100) / payload.total);
    });
    return () => unlisten.then((stop) => stop());
  });

  function install(hit) {
    const args = { kind, projectId: hit.project_id, title: hit.title, instanceId: inst.id };
    return withBusy(args.projectId, () => {
      const job = queue.then(async () => {
        active = args.projectId;
        percent = null;
        try {
          await call('install_project', args);
          await loadInstalled();
        } finally {
          active = null;
        }
      });
      queue = job.catch(() => {});
      return job;
    });
  }

  async function toggle(f) {
    await call('toggle_installed', { kind, instanceId: inst.id, file: f.file });
    await loadInstalled();
  }
  async function remove(f) {
    await call('remove_installed', { kind, instanceId: inst.id, file: f.file });
    await loadInstalled();
  }
  async function addFile() {
    if (await call('add_local_file', { kind, instanceId: inst.id })) await loadInstalled();
  }
  const optimize = () =>
    withBusy('pack', async () => {
      const skipped = await call('install_optimization', { instanceId: inst.id });
      toast(skipped.length ? t('optimizeSkipped', { version: inst.mc_version }) : t('optimizeDone'));
      await loadInstalled();
    });
</script>

{#snippet downloadButton(id, label, run, icon)}
  {@const done = active === id ? percent : null}
  <button class="install" class:loading={busy.has(id)} style:--done="{done ?? 0}%" disabled={busy.has(id)} onclick={run}>
    {#if icon && !busy.has(id)}<Icon name={icon} size={18} />{/if}
    {!busy.has(id) ? label : done === null ? t('installing') : `${done}%`}
  </button>
{/snippet}

{#snippet installControl(h)}
  {#if outdated.has(h.project_id)}
    {@render downloadButton(h.project_id, t('update'), () => install(h))}
  {:else if installedIds.has(h.project_id)}
    <span class="done"><Icon name="check" size={18} />{t('alreadyInstalled')}</span>
  {:else}
    {@render downloadButton(h.project_id, t('install'), () => install(h), 'download')}
  {/if}
{/snippet}

{#snippet name(id, title)}
  <button class="name" title={t('openPage')} onclick={() => (opened = id)}>{title}</button>
{/snippet}

<section class="pane">
  <div class="bar">
    <label class="search">
      <Icon name="search" size={20} />
      <input bind:value={query} placeholder={t(tab === 'installed' ? 'searchInstalled' : placeholder[tab])} spellcheck="false" />
    </label>
    <button class="ghost refresh" title={t('refresh')} aria-label={t('refresh')} disabled={loading || noLoader} onclick={refresh}>
      <Icon name="refresh" size={20} />
    </button>
  </div>

  <div class="tabs" role="tablist">
    {#each tabs as k}
      <button role="tab" aria-selected={tab === k} class:on={tab === k} onclick={() => show(k)}>
        {#if k === 'mod'}<Icon name="puzzle" size={18} />{/if}{t(tabLabel[k])}
      </button>
    {/each}
    <span class="target">{target}</span>
  </div>

  {#if tab === 'installed'}
    <div class="tools">
      <div class="chips">
        {#each ['mod', 'shader', 'resourcepack'] as k}
          <button class:on={installedKind === k} onclick={() => ((installedKind = k), (query = ''))}>{t(tabLabel[k])}</button>
        {/each}
      </div>
      <button class="ghost" onclick={addFile}><Icon name="plus" size={18} />{t('addFile')}</button>
      <button class="ghost" onclick={() => call('open_folder', { instanceId: inst.id, sub: folders[kind] })}>
        <Icon name="folder" size={18} />{t('openFolder')}
      </button>
      {#if kind === 'mod' && inst.loader === 'fabric'}
        <button class="ghost pack" disabled={busy.has('pack') || packDone} onclick={optimize}>
          <Icon name={packDone ? 'check' : 'bolt'} size={18} />{t(packLabel)}
        </button>
      {/if}
    </div>
    <ul class="list" bind:this={list}>
      {#each listed as f (f.file)}
        <li class:off={!f.enabled}>
          {#if f.icon}<img src={f.icon} alt="" />{:else}<span class="tile">{f.title[0]?.toUpperCase()}</span>{/if}
          <div class="text">{#if f.project_id}{@render name(f.project_id, f.title)}{:else}<b>{f.title}</b>{/if}<small>{f.file.replace(/\.disabled$/, '')}</small></div>
          {#if f.update}
            {@render downloadButton(f.project_id, t('update'), () => update(f))}
          {/if}
          <label class="switch" title={f.enabled ? t('enabled') : t('disabled')}>
            <input type="checkbox" checked={f.enabled} onchange={() => toggle(f)} />
          </label>
          <button class="icon" title={t('remove')} onclick={() => remove(f)}><Icon name="trash" size={18} /></button>
        </li>
      {/each}
      {#if !listed.length}<li class="empty">{t(installedFiles.length ? 'noMatch' : 'emptyInstalled')}</li>{/if}
    </ul>
  {:else if noLoader}
    <p class="empty">{t('needFabric')}</p>
  {:else}
    <ul class="list" {onscroll} bind:this={list}>
      {#each hits as h (h.project_id)}
        <li>
          {#if h.icon_url}<img src={h.icon_url} alt="" loading="lazy" />{:else}<span class="tile">{h.title[0]}</span>{/if}
          <div class="text">
            {@render name(h.project_id, h.title)}
            <p>{h.description}</p>
            <small>{h.author} · {t('downloads', { n: compact.format(h.downloads) })}</small>
          </div>
          {@render installControl(h)}
        </li>
      {/each}
      {#if loading}<li class="empty">{t('loading')}</li>{/if}
      {#if failed && !loading}
        <li class="empty fail"><span>{t('loadFailed')}</span><small>{failed}</small><button class="ghost" onclick={() => search({ append: hits.length > 0 })}>{t('retry')}</button></li>
      {:else if !hits.length && !loading}
        <li class="empty">{t('nothingFound', { version: inst.mc_version })}</li>
      {/if}
    </ul>
  {/if}

  {#if opened}
    <ProjectPage projectId={opened} {kind} instanceId={instanceId} action={installControl} onclose={() => (opened = null)} />
  {/if}
</section>

<style>
  .pane { position: relative; height: 100%; display: flex; flex-direction: column; min-height: 0; padding: 14px 20px 0; gap: 12px; }
  .bar { display: flex; gap: 10px; }
  .refresh { display: grid; place-items: center; width: 50px; flex: none; }
  .search { flex: 1; min-width: 0; display: flex; align-items: center; gap: 12px; background: var(--raise); border: 1px solid var(--line); border-radius: var(--r-md); padding: 0 16px; color: var(--mute); }
  .search:focus-within { border-color: rgba(255, 255, 255, 0.35); }
  .search input { flex: 1; border: 0; background: none; padding: 14px 0; color: var(--text); font-size: 15px; }

  .tabs { display: flex; align-items: center; gap: 6px; border-bottom: 1px solid var(--line); padding-left: 4px; }
  .tabs button { display: flex; align-items: center; gap: 8px; padding: 10px 14px; font-weight: 600; color: var(--mute); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { color: var(--text); border-bottom-color: var(--text); }
  .target { margin-left: auto; color: var(--mute); font-size: 12.5px; font-weight: 600; padding: 4px 10px; border: 1px solid var(--line); border-radius: 999px; margin-bottom: 6px; }

  .tools { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
  .chips { display: flex; gap: 4px; padding: 4px; background: var(--raise); border-radius: 999px; }
  .chips button { padding: 6px 14px; border-radius: 999px; font-weight: 600; color: var(--mute); }
  .chips button.on { background: var(--brand); color: var(--brand-ink); }

  .list { list-style: none; padding: 0 0 24px; display: grid; gap: 8px; overflow-y: auto; align-content: start; flex: 1; min-height: 0; }
  li { display: flex; align-items: center; gap: 16px; padding: 12px 16px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); }
  li:hover { background: var(--row-hover); }
  li.off { opacity: 0.55; }
  li.empty { background: none; border: 0; justify-content: center; color: var(--mute); padding: 28px 0; }
  img, .tile { width: 48px; height: 48px; border-radius: 10px; flex: none; object-fit: cover; background: var(--raise); }
  .tile { display: grid; place-items: center; font-weight: 800; font-size: 19px; color: var(--mute); }
  .text { flex: 1; min-width: 0; display: grid; gap: 1px; }
  .text b, .name { font-size: 15px; font-weight: 700; }
  .name { justify-self: start; max-width: 100%; padding: 0; text-align: left; }
  .name:hover { color: var(--brand); text-decoration: underline; }
  .pack:disabled { background: var(--raise); color: var(--mute); }
  .text p { color: var(--mute); display: -webkit-box; -webkit-line-clamp: 1; line-clamp: 1; -webkit-box-orient: vertical; overflow: hidden; }
  .text small { color: var(--faint); }
  .install { display: flex; align-items: center; gap: 8px; background: var(--raise); border: 1px solid var(--line); font-weight: 600; padding: 9px 16px; border-radius: var(--r-sm); min-width: 130px; justify-content: center; }
  .install:not(:disabled):hover { background: var(--brand); color: var(--brand-ink); border-color: transparent; }
  .install.loading { opacity: 1; font-variant-numeric: tabular-nums; background: linear-gradient(90deg, color-mix(in srgb, var(--brand) 55%, transparent) var(--done), var(--raise) var(--done)); }
  .done { display: flex; align-items: center; gap: 6px; color: var(--ok); font-weight: 600; min-width: 130px; justify-content: center; }
  .switch input { accent-color: var(--brand); width: 18px; height: 18px; padding: 0; cursor: pointer; }
  .icon { width: 36px; height: 36px; border-radius: 9px; color: var(--mute); display: grid; place-items: center; }
  .icon:hover { color: var(--danger); background: var(--raise); }
  .empty { padding: 40px 0; color: var(--mute); text-align: center; }
  li.fail { flex-direction: column; gap: 12px; }
  li.fail small { max-width: 100%; overflow-wrap: anywhere; user-select: text; }
</style>
