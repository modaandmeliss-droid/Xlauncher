<script>
  import { app } from './state.svelte.js';
  import { glass, modes, setGlass, setClarity, setRound } from './glass.svelte.js';

  const texts = {
    uk: { clarity: 'Прозорість', round: 'Заокруглені краї', full: 'Неперевершений', medium: 'Середнє', off: 'Вимк.', hint: 'Неперевершений показує розмитий робочий стіл, Середнє — розмитий фон лаунчера. В OLED режимі скло вимкнене.' },
    ru: { clarity: 'Прозрачность', round: 'Скруглённые края', full: 'Непревзойдённый', medium: 'Средний', off: 'Выкл.', hint: 'Непревзойдённый показывает размытый рабочий стол, Средний — размытый фон лаунчера. В OLED режиме стекло выключено.' },
    en: { clarity: 'Transparency', round: 'Rounded corners', full: 'Ultimate', medium: 'Medium', off: 'Off', hint: 'Ultimate shows your blurred desktop, Medium a blurred launcher backdrop. OLED mode turns glass off.' },
  };
  const text = $derived(texts[app.settings.language] ?? texts.en);
</script>

<div class="glass">
  <div class="row">
    <b>Liquid Glass:</b>
    <div class="options" role="radiogroup" aria-label="Liquid Glass">
      {#each modes as mode}
        <button role="radio" aria-checked={glass.mode === mode} class:on={glass.mode === mode} onclick={() => setGlass(mode)}>{text[mode]}</button>
      {/each}
    </div>
  </div>
  <p>{text.hint}</p>
  {#if glass.mode === 'full'}
    <label>
      <span class="row">{text.clarity}<b>{glass.clarity}%</b></span>
      <input type="range" min="0" max="90" step="5" value={glass.clarity} oninput={(e) => setClarity(e.currentTarget.valueAsNumber)} />
    </label>
  {/if}
  <label>
    <span class="row">{text.round}<b>{glass.round}%</b></span>
    <input type="range" min="0" max="200" step="10" value={glass.round} oninput={(e) => setRound(e.currentTarget.valueAsNumber)} />
  </label>
</div>

<style>
  .glass { display: grid; gap: 8px; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .options { display: flex; gap: 4px; padding: 4px; background: var(--raise); border-radius: 999px; }
  button { padding: 6px 14px; border-radius: 999px; font-weight: 600; color: var(--mute); }
  button.on { background: var(--brand); color: var(--brand-ink); }
  p { color: var(--mute); font-size: 13px; }
  label { display: grid; gap: 6px; }
  input { accent-color: var(--brand); padding: 0; }
</style>
