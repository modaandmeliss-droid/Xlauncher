<script>
  import { app } from './state.svelte.js';
  import { glass, modes, setGlass, setClarity, setBlur } from './glass.svelte.js';

  const texts = {
    uk: { clarity: 'Прозорість', blur: 'Блюр', levels: ['Немає', 'Легкий', 'Сильний'], full: 'Неперевершений', medium: 'Середнє', off: 'Вимк.', hint: 'Неперевершений показує розмитий робочий стіл, Середнє — розмитий фон лаунчера. В OLED режимі скло вимкнене.' },
    ru: { clarity: 'Прозрачность', blur: 'Блюр', levels: ['Нет', 'Лёгкий', 'Сильный'], full: 'Непревзойдённый', medium: 'Средний', off: 'Выкл.', hint: 'Непревзойдённый показывает размытый рабочий стол, Средний — размытый фон лаунчера. В OLED режиме стекло выключено.' },
    en: { clarity: 'Transparency', blur: 'Blur', levels: ['None', 'Light', 'Strong'], full: 'Ultimate', medium: 'Medium', off: 'Off', hint: 'Ultimate shows your blurred desktop, Medium a blurred launcher backdrop. OLED mode turns glass off.' },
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
    <div class="sliders">
      <label>
        <span class="row">{text.clarity}<b>{glass.clarity}%</b></span>
        <input type="range" min="0" max="90" step="5" value={glass.clarity} oninput={(e) => setClarity(e.currentTarget.valueAsNumber)} />
      </label>
      <label>
        <span class="row">{text.blur}<b>{text.levels[glass.blur]}</b></span>
        <input type="range" min="0" max="2" value={glass.blur} onchange={(e) => setBlur(e.currentTarget.valueAsNumber)} />
      </label>
    </div>
  {/if}
</div>

<style>
  .glass { display: grid; gap: 8px; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
  .options { display: flex; gap: 4px; padding: 4px; background: var(--raise); border-radius: 999px; }
  button { padding: 6px 14px; border-radius: 999px; font-weight: 600; color: var(--mute); }
  button.on { background: var(--brand); color: var(--brand-ink); }
  p { color: var(--mute); font-size: 13px; }
  .sliders { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  label { display: grid; gap: 6px; }
  input { accent-color: var(--brand); padding: 0; }
</style>
