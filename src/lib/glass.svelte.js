import { Effect, getCurrentWindow } from '@tauri-apps/api/window';
import '../glass.css';
import { setFrosted } from './corners.svelte.js';

export const modes = ['full', 'medium', 'off'];

const saved = localStorage.getItem('glass');

function stored(key, fallback, max) {
  const value = Number.parseInt(localStorage.getItem(key), 10);
  return value >= 0 && value <= max ? value : fallback;
}

export const glass = $state({
  mode: modes.includes(saved) ? saved : 'off',
  clarity: stored('glass-clarity', 55, 90),
  blur: stored('glass-blur', 2, 2),
});

function paint() {
  const { style } = document.documentElement;
  if (glass.mode === 'full') style.setProperty('--solid', (100 - glass.clarity) / 100);
  else style.removeProperty('--solid');
}

const backdrops = [null, Effect.Blur, Effect.Acrylic];
let queue = Promise.resolve();

async function backdrop(effect) {
  try {
    const win = getCurrentWindow();
    await win.clearEffects();
    if (effect) await win.setEffects({ effects: [effect] });
  } catch (error) {
    console.warn('window effects', error);
  }
}

function refresh() {
  const effect = glass.mode === 'full' ? backdrops[glass.blur] : null;
  setFrosted(Boolean(effect));
  queue = queue.then(() => backdrop(effect));
}

function apply(mode) {
  const root = document.documentElement;
  if (mode === 'off') delete root.dataset.glass;
  else root.dataset.glass = mode;
  paint();
  refresh();
}

export function setGlass(mode) {
  glass.mode = mode;
  localStorage.setItem('glass', mode);
  apply(mode);
}

export function setBlur(value) {
  glass.blur = value;
  localStorage.setItem('glass-blur', value);
  refresh();
}

export function setClarity(value) {
  glass.clarity = value;
  localStorage.setItem('glass-clarity', value);
  paint();
}

apply(glass.mode);
