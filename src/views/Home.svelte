<script>
  import { app, current, toast } from '../lib/state.svelte.js';
  import { t } from '../lib/i18n.svelte.js';
  import { call } from '../lib/actions.svelte.js';
  import logo from '../assets/logo3d.png';
  import chain from '../assets/link.png';

  const inst = $derived(current());
  const instanceId = $derived(inst.id);
  const crashed = $derived(app.crash?.instance === instanceId);
  const tab = $derived(app.homeTab === 'crash' && !crashed ? 'welcome' : app.homeTab);
  const tabs = $derived(['welcome', 'log', ...(crashed ? ['crash'] : [])]);
  const labels = { welcome: 'tabWelcome', log: 'tabLog', crash: 'tabCrash' };

  let log = $state('');
  let crash = $state(null);
  let link = $state('');
  let busy = $state(false);
  let box = $state();

  const lines = $derived((tab === 'crash' ? (crash?.text ?? '') : log).split('\n').slice(-1500));

  function level(line) {
    if (/\/(ERROR|FATAL)\]|Exception\b|Error\b|^\s+at |^Caused by/.test(line)) return 'error';
    return /\/WARN\]|\bWARN(ING)?\b/.test(line) ? 'warn' : '';
  }

  $effect(() => {
    if (tab !== 'log') return;
    const id = instanceId;
    let known = 0;
    let pending = false;
    let alive = true;
    log = '';

    async function poll() {
      if (pending) return;
      pending = true;
      const chunk = await call('read_log', { instanceId: id, known }, { quiet: true }).catch(() => null);
      pending = false;
      if (!alive || !chunk) return;
      const follow = !box || box.scrollTop + box.clientHeight >= box.scrollHeight - 40;
      known = chunk.size;
      log = chunk.text;
      if (follow) requestAnimationFrame(() => box && (box.scrollTop = box.scrollHeight));
    }

    poll();
    const timer = setInterval(poll, 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  });

  $effect(() => {
    crash = null;
    link = '';
    const id = instanceId;
    if (!crashed) return;
    call('crash_info', { instanceId: id }).then((found) => id === instanceId && (crash = found));
  });

  async function share() {
    busy = true;
    try {
      link = await call('share_report', { instanceId });
      await navigator.clipboard.writeText(link);
      toast(t('linkCopied'));
    } catch {
      return;
    } finally {
      busy = false;
    }
  }
</script>

<section class="home">
  <div class="tabs" role="tablist">
    {#each tabs as key (key)}
      <button role="tab" aria-selected={tab === key} class={{ on: tab === key }} onclick={() => (app.homeTab = key)}>
        {t(labels[key])}{key === 'crash' ? ` (${inst.name})` : ''}
      </button>
    {/each}
  </div>

  {#if tab === 'welcome'}
    <div class="welcome"><img src={logo} alt="XLauncher" width="300" height="300" /></div>
  {:else}
    {#if tab === 'crash'}
      <header>
        <div>
          <b>{t('crashTitle', { code: app.crash.code })}</b>
          <p>{crash?.cause ? t(`cause_${crash.cause.kind}`) : t('cause_unknown')}</p>
          {#if crash?.cause?.detail}<small>{crash.cause.detail}</small>{/if}
          {#if link}<button class="url" onclick={() => call('open_link', { url: link })}>{link}</button>{/if}
        </div>
        <div class="actions">
          <button class="collect" onclick={() => call('open_report', { instanceId })}>{t('collectReport')}</button>
          <button class="share" disabled={busy} title={t('shareHint')} onclick={share}>
            <i class="chain" style:mask-image="url({chain})"></i>{busy ? t('loading') : t('getLink')}
          </button>
        </div>
      </header>
    {/if}
    <div class="console" bind:this={box}>
      {#each lines as line, i (i)}
        <div class={level(line)}>{line}</div>
      {/each}
      {#if tab === 'log' && !log}<p class="empty">{t('logEmpty')}</p>{/if}
    </div>
  {/if}
</section>

<style>
  .home { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .tabs { display: flex; gap: 2px; padding: 0 2px; }
  .tabs button { padding: 10px 14px; font-size: 16px; color: var(--mute); }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { background: var(--raise); color: var(--text); }
  .welcome { flex: 1; min-height: 0; display: grid; place-items: center; background: linear-gradient(180deg, color-mix(in srgb, var(--brand) 60%, #0c0c12) 0%, color-mix(in srgb, var(--brand) 26%, #14151b) 48%, #1a1c23 100%); }
  .welcome img { width: min(300px, 46%); height: auto; filter: drop-shadow(0 22px 40px rgba(0, 0, 0, 0.45)); }
  header { display: flex; gap: 16px; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  header > div:first-child { flex: 1; min-width: 0; display: grid; gap: 2px; align-content: start; user-select: text; }
  header b { font-size: 15px; }
  header p { color: var(--mute); }
  header small { color: var(--faint); overflow-wrap: anywhere; }
  .url { justify-self: start; padding: 0; color: var(--brand); text-decoration: underline; }
  .actions { display: grid; gap: 6px; align-content: start; min-width: 200px; }
  .actions button { display: flex; align-items: center; justify-content: center; gap: 8px; min-height: 30px; padding: 4px 12px; border-radius: 4px; }
  .collect { background: var(--raise); }
  .collect:hover { background: var(--hover); }
  .share { background: var(--brand); color: #0a0a0a; font-weight: 600; }
  .chain { width: 22px; height: 22px; flex: none; background: currentColor; mask-size: contain; }
  .share:not(:disabled):hover { filter: brightness(1.1); }
  .console { flex: 1; min-height: 0; overflow: auto; padding: 8px; font: 12px/1.35 Consolas, 'Cascadia Mono', monospace; user-select: text; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--mute); }
  .console .error { color: #ff6b6b; }
  .console .warn { color: #f2c14e; }
  .empty { padding: 30px; text-align: center; font-family: inherit; }
</style>
