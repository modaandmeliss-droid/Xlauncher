<script>
  let { value, onpick } = $props();
  let open = $state(false);

  const languages = [
    ['uk', 'Українська'],
    ['ru', 'Русский'],
    ['en', 'English'],
  ];
  const name = $derived(languages.find(([code]) => code === value)?.[1] ?? value);

  function pick(code) {
    open = false;
    if (code !== value) onpick(code);
  }
</script>

<!-- Windows has no flag emoji, so the flags are drawn here -->
{#snippet flag(code)}
  <svg width="22" height="15" viewBox="0 0 60 40" aria-hidden="true">
    {#if code === 'uk'}
      <path fill="#0057b7" d="M0 0h60v20H0z" />
      <path fill="#ffd700" d="M0 20h60v20H0z" />
    {:else if code === 'ru'}
      <path fill="#fff" d="M0 0h60v40H0z" />
      <path fill="#0039a6" d="M0 13.33h60v13.34H0z" />
      <path fill="#d52b1e" d="M0 26.67h60V40H0z" />
    {:else}
      <path fill="#012169" d="M0 0h60v40H0z" />
      <path stroke="#fff" stroke-width="8" d="M0 0l60 40M60 0L0 40" />
      <path stroke="#c8102e" stroke-width="3" d="M0 0l60 40M60 0L0 40" />
      <path stroke="#fff" stroke-width="13" d="M30 0v40M0 20h60" />
      <path stroke="#c8102e" stroke-width="8" d="M30 0v40M0 20h60" />
    {/if}
  </svg>
{/snippet}

<svelte:window onkeydown={(e) => e.key === 'Escape' && (open = false)} />

<div class="picker">
  <button class="current" aria-expanded={open} onclick={() => (open = !open)}>
    {@render flag(value)}{name}<span class="arrow">▾</span>
  </button>
  {#if open}
    <button class="dismiss" tabindex="-1" aria-hidden="true" onclick={() => (open = false)}></button>
    <div class="menu">
      {#each languages as [code, label]}
        <button class:on={code === value} onclick={() => pick(code)}>{@render flag(code)}{label}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .picker { position: relative; }
  .current, .menu button { display: flex; align-items: center; gap: 10px; text-align: left; }
  .current { min-width: 170px; padding: 9px 12px; background: var(--raise); border: 1px solid var(--line); border-radius: var(--r-sm); }
  .arrow { margin-left: auto; color: var(--mute); }
  svg { flex: none; border-radius: 2px; }
  .dismiss { position: fixed; inset: 0; z-index: 5; cursor: default; }
  .menu { position: absolute; right: 0; bottom: calc(100% + 6px); z-index: 6; width: 100%; display: grid; gap: 2px; padding: 5px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); }
  .menu button { padding: 8px 10px; border-radius: 7px; }
  .menu button:hover { background: var(--raise); }
  .menu button.on { box-shadow: inset 0 0 0 1px var(--brand); }
</style>
