<script>
  import { app } from './state.svelte.js';
  import { corners, setRadius } from './corners.svelte.js';

  const titles = { uk: 'Заокруглені краї вікна', ru: 'Скруглённые края окна', en: 'Rounded window corners' };
</script>

<label>
  <span><b>{titles[app.settings.language] ?? titles.en}</b><b>{corners.radius} px</b></span>
  <input type="range" min="0" max="40" value={corners.radius} oninput={(e) => setRadius(e.currentTarget.valueAsNumber)} />
</label>

<style>
  label { display: grid; gap: 8px; }
  span { display: flex; justify-content: space-between; gap: 12px; }
  input { accent-color: var(--brand); padding: 0; }
</style>
