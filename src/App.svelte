<script>
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { app } from './lib/state.svelte.js';
  import { init } from './lib/actions.svelte.js';
  import Titlebar from './lib/Titlebar.svelte';
  import Sidebar from './lib/Sidebar.svelte';
  import Toasts from './lib/Toasts.svelte';
  import ProfileDialog from './lib/ProfileDialog.svelte';
  import InstanceDialog from './lib/InstanceDialog.svelte';
  import Debug from './lib/Debug.svelte';
  import Wardrobe from './lib/Wardrobe.svelte';
  import Launching from './lib/Launching.svelte';
  import Snow from './lib/Snow.svelte';
  import Home from './views/Home.svelte';
  import Mods from './views/Mods.svelte';
  import Settings from './views/Settings.svelte';
  import Utilities from './views/Utilities.svelte';
  import { watchResources } from './lib/monitor.svelte.js';
  import { checkUpdate } from './lib/update.svelte.js';

  let failure = $state('');
  onMount(() => {
    init().then(() => checkUpdate()).catch((e) => (failure = String(e)));
  });

  const close = () => (app.dialog = null);

  $effect(watchResources);

  $effect(() => {
    const selected = app.instances.find((i) => i.id === app.selected_instance);
    if (!app.ready || !app.settings.prepare_ahead || !selected?.ready) return;
    if (Object.keys(app.states).length) return;
    invoke('preload', { instanceId: selected.id }).catch(() => {});
  });
</script>

{#if failure}
  <p class="fatal">{failure}</p>
{:else if app.ready}
  <div class="shell">
    <Titlebar />
    <div class="body" class:full={app.view === 'settings'}>
      {#if app.view !== 'settings'}<Sidebar />{/if}
      <main>
        {#if app.view === 'settings'}<Settings />{:else if app.view === 'utils'}<Utilities />{:else if app.view === 'home'}<Home /><Launching />{:else}<Mods /><Launching />{/if}
      </main>
    </div>
  </div>
  <Snow />

  {#if app.dialog?.type === 'profile'}
    <ProfileDialog onclose={close} />
  {:else if app.dialog?.type === 'debug'}
    <Debug />
  {:else if app.dialog?.type === 'wardrobe'}
    <Wardrobe />
  {:else if app.dialog?.type === 'instance'}
    <InstanceDialog mode={app.dialog.mode} id={app.dialog.id} onclose={close} />
  {/if}
{/if}
<Toasts />

<style>
  .fatal { padding: 48px; color: var(--danger); user-select: text; }
  .shell { height: 100%; display: grid; grid-template-rows: 44px 1fr; }
  .body { display: grid; grid-template-columns: 220px 1fr; min-height: 0; }
  .body.full { grid-template-columns: 1fr; }
  main { position: relative; min-height: 0; min-width: 0; overflow: hidden; }
</style>
