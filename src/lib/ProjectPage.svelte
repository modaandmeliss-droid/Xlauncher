<script>
  import { marked } from 'marked';
  import DOMPurify from 'dompurify';
  import { app } from './state.svelte.js';
  import { t } from './i18n.svelte.js';
  import { call } from './actions.svelte.js';

  let { projectId, kind, instanceId, action, onclose } = $props();

  let data = $state(null);
  let failed = $state('');
  let tab = $state('description');
  let trail = $state([]);
  let view;

  const tabs = { description: 'tabDescription', gallery: 'tabGallery', versions: 'tabVersions' };
  const links = [['source_url', 'source'], ['issues_url', 'issues'], ['wiki_url', 'wiki'], ['discord_url', 'discord']];

  const shown = $derived(trail.at(-1) ?? projectId);
  const project = $derived(data?.project);
  const compact = $derived(new Intl.NumberFormat(app.settings.language, { notation: 'compact' }));
  const body = $derived(
    project
      ? DOMPurify.sanitize(marked.parse(project.body), {
          USE_PROFILES: { html: true },
          FORBID_TAGS: ['style', 'form', 'input', 'button', 'map', 'area'],
          FORBID_ATTR: ['style', 'class', 'id'],
        })
      : '',
  );

  async function load() {
    const wanted = shown;
    data = null;
    failed = '';
    tab = 'description';
    view?.scrollTo(0, 0);
    try {
      const found = await call('project_page', { kind, projectId: wanted, instanceId }, { quiet: true });
      if (wanted === shown) data = found;
    } catch (e) {
      if (wanted === shown) failed = String(e);
    }
  }

  $effect(() => {
    load();
  });

  const open = (url) => call('open_link', { url });
  const back = () => (trail.length ? (trail = trail.slice(0, -1)) : onclose());

  function linkedProject(url) {
    const found = /^https?:\/\/(?:www\.)?modrinth\.com\/(mod|shader|resourcepack)\/([\w-]+)\/?(?:[?#].*)?$/i.exec(url);
    return found?.[1].toLowerCase() === kind ? found[2] : null;
  }

  function follow(e) {
    const link = e.target.closest('a');
    if (!link) return;
    e.preventDefault();
    const url = link.getAttribute('href');
    const next = linkedProject(url);
    if (next) trail = [...trail, next];
    else if (/^https?:\/\//i.test(url)) open(url);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && back()} />

<div class="project" bind:this={view}>
  <button class="ghost back" onclick={back}>← {t('back')}</button>

  {#if failed}
    <p class="note">{t('loadFailed')}<small>{failed}</small><button class="ghost" onclick={load}>{t('retry')}</button></p>
  {:else if !project}
    <p class="note">{t('loading')}</p>
  {:else}
    <header>
      {#if project.icon_url}<img src={project.icon_url} alt="" />{/if}
      <div>
        <h2>{project.title}</h2>
        <p>{project.description}</p>
        <small>{t('downloads', { n: compact.format(project.downloads) })} · {t('followers', { n: compact.format(project.followers) })} · {project.categories.join(', ')}</small>
      </div>
      {@render action({ project_id: project.id, title: project.title })}
    </header>

    <nav>
      {#each Object.entries(tabs) as [key, label]}
        <button class:on={tab === key} onclick={() => (tab = key)}>{t(label)}</button>
      {/each}
      <span></span>
      {#each links as [field, label]}
        {#if project[field]}<button class="out" onclick={() => open(project[field])}>{t(label)} ↗</button>{/if}
      {/each}
      <button class="out" onclick={() => open(`https://modrinth.com/project/${project.slug}`)}>Modrinth ↗</button>
    </nav>

    {#if tab === 'description'}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <article onclick={follow} onauxclick={follow}>{@html body}</article>
    {:else if tab === 'gallery'}
      <div class="gallery">
        {#each project.gallery as shot (shot.url)}
          <figure>
            <img src={shot.url} alt={shot.title ?? ''} loading="lazy" />
            {#if shot.title}<figcaption>{shot.title}</figcaption>{/if}
          </figure>
        {:else}
          <p class="note">{t('noGallery')}</p>
        {/each}
      </div>
    {:else}
      <ul>
        {#each data.versions as v (v.id)}
          <li>
            <b>{v.version_number}</b>
            <span class={v.version_type}>{v.version_type}</span>
            <small>{new Date(v.date_published).toLocaleDateString(app.settings.language)} · {t('downloads', { n: compact.format(v.downloads) })}</small>
          </li>
        {:else}
          <li class="note">{t('noVersions')}</li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .project { position: absolute; inset: 0; z-index: 2; overflow-y: auto; background: var(--bg); padding: 14px 20px 24px; display: flex; flex-direction: column; gap: 14px; }
  .project > * { flex: none; }
  .back { align-self: flex-start; }
  header { display: flex; align-items: center; gap: 16px; }
  header > img { width: 72px; height: 72px; border-radius: 14px; flex: none; }
  header > div { flex: 1; min-width: 0; }
  h2 { font-size: 22px; font-weight: 800; }
  header p { color: var(--mute); }
  small { color: var(--faint); }
  nav { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; border-bottom: 1px solid var(--line); }
  nav span { margin-left: auto; }
  nav button { padding: 9px 12px; font-weight: 600; color: var(--mute); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  nav button:hover { color: var(--text); }
  nav button.on { color: var(--text); border-bottom-color: var(--brand); }
  article { user-select: text; overflow-wrap: anywhere; line-height: 1.6; }
  article :global(:is(h1, h2, h3, h4, p, ul, ol, pre, table, blockquote, details)) { margin-bottom: 12px; }
  article :global(img) { max-width: 100%; height: auto; }
  article :global(a) { color: var(--brand); cursor: pointer; }
  article :global(:is(ul, ol)) { padding-left: 22px; }
  article :global(:is(pre, code)) { background: var(--raise); border-radius: 6px; padding: 1px 5px; }
  article :global(pre) { padding: 12px; overflow-x: auto; }
  article :global(table) { display: block; overflow-x: auto; border-collapse: collapse; }
  article :global(:is(td, th)) { border: 1px solid var(--line); padding: 6px 10px; }
  article :global(blockquote) { border-left: 3px solid var(--thumb); padding-left: 12px; color: var(--mute); }
  article :global(iframe) { display: none; }
  .gallery { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; }
  .gallery img { width: 100%; border-radius: var(--r-sm); }
  figcaption { color: var(--mute); }
  ul { list-style: none; padding: 0; display: grid; gap: 8px; }
  li { display: flex; gap: 12px; align-items: center; padding: 10px 14px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); }
  li small { margin-left: auto; }
  li span { color: var(--mute); font-size: 12px; }
  li span.release { color: var(--ok); }
  .note { display: grid; justify-items: center; gap: 10px; color: var(--mute); padding: 28px 0; text-align: center; }
</style>
