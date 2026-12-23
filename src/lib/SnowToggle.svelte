<script>
  import { app } from './state.svelte.js';
  import { snow, setSnow } from './snow-setting.svelte.js';

  const texts = {
    uk: ['Зимовий сніг', 'Сніг на кнопках. Навесні вимикається сам і повертається в грудні.'],
    ru: ['Зимний снег', 'Снег на кнопках. Весной выключается сам и возвращается в декабре.'],
    en: ['Winter snow', 'Snow on buttons. Turns itself off in spring and returns in December.'],
  };
  const text = $derived(texts[app.settings.language] ?? texts.en);
</script>

<label>
  <input type="checkbox" checked={snow.enabled} onchange={(e) => setSnow(e.currentTarget.checked)} />
  <span><b>{text[0]}</b><small>{text[1]}</small></span>
</label>

<style>
  label { display: flex; gap: 14px; align-items: flex-start; cursor: pointer; }
  input { accent-color: var(--brand); width: 18px; height: 18px; padding: 0; margin-top: 2px; flex: none; }
  span { display: grid; gap: 2px; }
  small { color: var(--mute); font-size: 13px; }
</style>
