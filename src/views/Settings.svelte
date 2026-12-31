<script>
  import { version } from '../../package.json';
  import { app, toast } from '../lib/state.svelte.js';
  import { t } from '../lib/i18n.svelte.js';
  import { call, saveSettings, applyAccent, applyTheme } from '../lib/actions.svelte.js';
  import Icon from '../lib/Icon.svelte';
  import wheel from '../assets/color-wheel.png';
  import LanguagePicker from '../lib/LanguagePicker.svelte';
  import SnowToggle from '../lib/SnowToggle.svelte';
  import GlassPicker from '../lib/GlassPicker.svelte';
  import CornerSlider from '../lib/CornerSlider.svelte';
  import { updateText, checkUpdate } from '../lib/update.svelte.js';

  let taps = 0;
  function secret() {
    if (++taps < 10) return;
    taps = 0;
    app.dialog = { type: 'debug' };
  }

  let draft = $state({ ...app.settings });
  const maxRam = Math.max(2048, Math.floor((app.total_ram_mb * 0.75) / 256) * 256);

  let repairing = $state(false);
  async function repair() {
    repairing = true;
    try {
      await call('repair');
      toast(t('repairDone'));
    } finally {
      repairing = false;
    }
  }

  const presets = ['#8b5cf6', '#f97316', '#3b82f6', '#22c55e', '#ef4444', '#ec4899', '#eab308', '#14b8a6'];

  function pickAccent(value) {
    draft.accent = value;
    applyAccent(value);
    commit();
  }

  let timer;
  function commit() {
    clearTimeout(timer);
    timer = setTimeout(() => saveSettings({ ...draft }), 350);
  }
</script>

<section class="page">
  <header>
    <button class="back" title={t('back')} aria-label={t('back')} onclick={() => (app.view = 'mods')}>
      <Icon name="back" size={24} />
    </button>
    <h1>{t('settingsTitle')}</h1>
  </header>

  <div class="group">
    <div class="head"><b>{t('memory')}</b><span class="val">{(draft.ram_mb / 1024).toFixed(1)} {t('gb')}</span></div>
    <input type="range" min="1024" max={maxRam} step="256" bind:value={draft.ram_mb} oninput={commit} />
    <p class="hint">{t('memoryHint')}</p>
  </div>

  <div class="group">
    <div class="head"><b>{t('accentColor')}</b><span class="val">{draft.accent}</span></div>
    <div class="swatches">
      {#each presets as c}
        <button class="swatch" class:on={draft.accent === c} style:background={c} aria-label={c} onclick={() => pickAccent(c)}></button>
      {/each}
      <label class="wheel" class:on={!presets.includes(draft.accent)}>
        <img src={wheel} alt="" />
        <input type="color" value={draft.accent} oninput={(e) => pickAccent(e.currentTarget.value)} aria-label={t('accentColor')} />
      </label>
    </div>
    <p class="hint">{t('accentHint')}</p>
  </div>

  <label class="toggle">
    <input type="checkbox" bind:checked={draft.oled} onchange={() => { applyTheme(draft.oled); commit(); }} />
    <span><b>{t('oled')}</b><small>{t('oledHint')}</small></span>
  </label>

  <GlassPicker />

  <CornerSlider />

  <SnowToggle />

  <label class="toggle">
    <input type="checkbox" bind:checked={draft.optimized_jvm} onchange={commit} />
    <span><b>{t('tunedJvm')}</b><small>{t('tunedJvmHint')}</small></span>
  </label>

  <label class="toggle">
    <input type="checkbox" bind:checked={draft.auto_optimize} onchange={commit} />
    <span><b>{t('autoOptimize')}</b><small>{t('autoOptimizeHint')}</small></span>
  </label>

  <label class="toggle">
    <input type="checkbox" bind:checked={draft.separate_folders} onchange={commit} />
    <span><b>{t('separateFolders')}</b><small>{t('separateFoldersHint')}</small></span>
  </label>

  <label class="toggle">
    <input type="checkbox" bind:checked={draft.close_to_tray} onchange={commit} />
    <span><b>{t('tray')}</b><small>{t('trayHint')}</small></span>
  </label>

  <div class="ahead">
    <label class="toggle">
      <input type="checkbox" bind:checked={draft.prepare_ahead} onchange={commit} />
      <span><b>{t('ahead')}</b><small>{t('aheadHint')}</small></span>
    </label>
    <button type="button" class="warn" aria-label={t('aheadWarn')}>!<span role="tooltip">{t('aheadWarn')}</span></button>
  </div>

  <div class="group">
    <label for="jvm"><b>{t('extraJvm')}</b></label>
    <input id="jvm" bind:value={draft.extra_jvm_args} oninput={commit} placeholder="-Dfoo=bar" spellcheck="false" />
  </div>

  <div class="group">
    <label for="java"><b>{t('javaPath')}</b></label>
    <input id="java" bind:value={draft.java_path} oninput={commit} placeholder="C:\Program Files\Java\jdk-21\bin\java.exe" spellcheck="false" />
    <p class="hint">{t('javaPathHint')}</p>
  </div>

  <div class="group inline">
    <b>{t('language')}</b>
    <LanguagePicker value={draft.language} onpick={(code) => { draft.language = code; commit(); }} />
  </div>

  <button class="ghost" disabled={repairing} onclick={repair}>
    <Icon name="bolt" size={18} />{t('repair')}
  </button>

  <button class="ghost" onclick={() => call('open_folder', { instanceId: '', sub: '' })}>
    <Icon name="folder" size={18} />{t('launcherFolder')}
  </button>

  <button class="ghost" onclick={() => checkUpdate({ manual: true })}>{updateText().check}</button>

  <button class="version" onclick={secret}>XLauncher {version} beta</button>
</section>

<style>
  .page { height: 100%; overflow-y: auto; padding: 28px 40px 40px; display: grid; gap: 22px; align-content: start; grid-template-columns: minmax(0, 680px); justify-content: center; }
  .page > :global(*) { max-width: 680px; }
  header { display: flex; align-items: center; gap: 12px; }
  .back { width: 40px; height: 40px; border-radius: var(--r-sm); display: grid; place-items: center; }
  .back:hover { background: var(--raise); }
  .version { justify-self: start; color: var(--faint); font-size: 12px; cursor: default; }
  h1 { font-size: 28px; font-weight: 800; letter-spacing: -0.01em; }
  .group { display: grid; gap: 8px; }
  .group.inline { display: flex; align-items: center; justify-content: space-between; }
  .head { display: flex; justify-content: space-between; }
  .val { font-weight: 700; }
  .hint, small { color: var(--mute); font-size: 13px; }
  input[type='range'] { accent-color: var(--brand); padding: 0; }
  input[type='checkbox'] { accent-color: var(--brand); width: 18px; height: 18px; padding: 0; margin-top: 2px; flex: none; }
  .toggle { display: flex; gap: 14px; align-items: flex-start; cursor: pointer; }
  .toggle span { display: grid; gap: 2px; }
  .ghost { width: fit-content; }
  .ahead { display: flex; gap: 12px; align-items: flex-start; }
  .warn { position: relative; flex: none; width: 22px; height: 22px; border-radius: 50%; background: #eab308; color: #0a0a0a; font-weight: 800; cursor: help; }
  .warn span { position: absolute; right: 0; bottom: calc(100% + 8px); width: 280px; padding: 10px 12px; border-radius: 10px; background: #1f1f26; border: 1px solid #eab308; color: #fff; font-size: 12.5px; font-weight: 500; text-align: left; visibility: hidden; z-index: 5; }
  .warn:hover span, .warn:focus-visible span { visibility: visible; }
  .swatches { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .swatch { width: 34px; height: 34px; border-radius: 10px; border: 2px solid transparent; }
  .swatch.on { border-color: #fff; }
  .wheel { position: relative; width: 34px; height: 34px; border-radius: 50%; border: 2px solid transparent; cursor: pointer; }
  .wheel.on { border-color: #fff; }
  .wheel:focus-within { outline: 2px solid rgba(255, 255, 255, 0.55); outline-offset: 2px; }
  .wheel img { display: block; width: 100%; height: 100%; }
  input[type='color'] { position: absolute; inset: 0; width: 100%; height: 100%; padding: 0; opacity: 0; cursor: pointer; }
</style>
