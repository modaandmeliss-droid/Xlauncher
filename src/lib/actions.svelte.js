import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { app, current, toast } from './state.svelte.js';
import { t } from './i18n.svelte.js';

const stopping = new Set();

export function applyAccent(hex) {
  const value = /^#[0-9a-f]{6}$/i.test(hex ?? '') ? hex : '#8b5cf6';
  const n = parseInt(value.slice(1), 16);
  const luminance = (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  const style = document.documentElement.style;
  style.setProperty('--brand', value);
  style.setProperty('--brand-ink', luminance > 0.5 ? '#0a0a0a' : '#ffffff');
}

export function applyTheme(oled) {
  document.documentElement.toggleAttribute('data-oled', Boolean(oled));
}

export function apply(dto) {
  Object.assign(app, dto);
  return dto;
}

export async function call(cmd, args, { quiet = false } = {}) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    if (!quiet) toast(String(e), 'error');
    throw e;
  }
}

export async function refreshSkin() {
  app.skin = app.selected_account ? await invoke('get_skin').catch(() => null) : null;
  app.cape = app.selected_account ? await invoke('get_cape').catch(() => null) : null;
}

export async function init() {
  apply(await invoke('bootstrap'));
  document.documentElement.lang = app.settings.language;
  applyAccent(app.settings.accent);
  applyTheme(app.settings.oled);
  app.ready = true;

  await listen('progress', (e) => (app.progress = e.payload));
  await listen('launch-state', (e) => {
    const { instance, state } = e.payload;
    if (state === 'idle') delete app.states[instance];
    else app.states[instance] = state;
    if (state === 'running') invoke('bootstrap').then(apply);
  });
  await listen('skin-failed', (e) => toast(t('skinFailed', { error: e.payload }), 'error'));
  await listen('game-exit', (e) => {
    const { instance, code } = e.payload;
    if (stopping.delete(instance)) return;
    if (code === 0 || code === null) return;
    app.crash = { instance, code };
    app.selected_instance = instance;
    app.view = 'home';
    app.homeTab = 'crash';
    invoke('select_instance', { id: instance }).catch(() => {});
  });

  if (!app.selected_account) app.dialog = { type: 'profile' };
  else refreshSkin();
}

export async function play() {
  const inst = current();
  if (!inst) return;
  if (!app.selected_account) {
    app.dialog = { type: 'profile' };
    toast(t('needAccount'));
    return;
  }
  app.progress = { stage: 'resolve', done: 0, total: 0 };
  if (app.crash?.instance === inst.id) app.crash = null;
  try {
    await invoke('launch', { instanceId: inst.id });
  } catch (e) {
    toast(`${t('launchFailed')}: ${e}`, 'error');
  }
}

export function stopGame() {
  const inst = current();
  if (!inst) return;
  stopping.add(inst.id);
  invoke('stop_game', { instanceId: inst.id });
}

export async function saveSettings(settings) {
  apply(await call('save_settings', { settings }));
  document.documentElement.lang = app.settings.language;
  applyAccent(app.settings.accent);
  applyTheme(app.settings.oled);
}
