<script>
  import { app } from './state.svelte.js';
  import { corners, setRadius } from './corners.svelte.js';

  const titles = { uk: 'Заокруглені краї вікна', ru: 'Скруглённые края окна', en: 'Rounded window corners' };
  const notes = {
    uk: 'З блюром Windows дозволяє лише 0, 4 або 8 px.',
    ru: 'С блюром Windows позволяет только 0, 4 или 8 px.',
    en: 'With blur on, Windows only allows 0, 4 or 8 px.',
  };
  const shown = $derived(!corners.frosted || corners.radius === 0 ? corners.radius : corners.radius <= 4 ? 4 : 8);
</script>

<label>
  <span><b>{titles[app.settings.language] ?? titles.en}</b><b>{shown} px</b></span>
  <input type="range" min="0" max="40" value={corners.radius} oninput={(e) => setRadius(e.currentTarget.valueAsNumber)} />
  {#if corners.frosted}
    <small>{notes[app.settings.language] ?? notes.en}</small>
  {/if}
</label>

<style>
  label { display: grid; gap: 8px; }
  span { display: flex; justify-content: space-between; gap: 12px; }
  small { color: var(--mute); }
  input { accent-color: var(--brand); padding: 0; }
</style>
