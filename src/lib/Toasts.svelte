<script>
  import { app } from './state.svelte.js';
</script>

<div class="stack" aria-live="polite">
  {#each app.toasts as toast (toast.id)}
    <div class="toast" class:error={toast.kind === 'error'}>{toast.text}</div>
  {/each}
</div>

<style>
  .stack {
    position: fixed;
    right: 20px;
    top: 56px;
    display: grid;
    gap: 8px;
    z-index: 100;
    max-width: 380px;
  }
  .toast {
    background: var(--raise);
    border: 1px solid var(--line);
    border-left: 3px solid var(--accent);
    border-radius: var(--r-sm);
    padding: 11px 14px;
    user-select: text;
    word-break: break-word;
  }
  .toast.error { border-left-color: var(--danger); }
</style>
