import { invoke } from '@tauri-apps/api/core';
import { app } from './state.svelte.js';

const LIMIT = 60;

export const monitor = $state({ now: null, history: [] });

let pending = false;

async function tick() {
  if (pending || (app.view !== 'utils' && !Object.keys(app.states).length)) return;
  pending = true;
  try {
    const sample = await invoke('resources');
    monitor.now = sample;
    monitor.history = [...monitor.history, sample].slice(-LIMIT);
  } catch {
    monitor.now = null;
  } finally {
    pending = false;
  }
}

export function watchResources() {
  const timer = setInterval(tick, 2000);
  return () => clearInterval(timer);
}
