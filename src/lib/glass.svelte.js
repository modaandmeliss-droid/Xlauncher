import { Effect, getCurrentWindow } from '@tauri-apps/api/window';
import '../glass.css';

export const modes = ['full', 'medium', 'off'];

const saved = localStorage.getItem('glass');

function stored(key, fallback, max) {
  const value = Number.parseInt(localStorage.getItem(key), 10);
  return value >= 0 && value <= max ? value : fallback;
}

export const glass = $state({
  mode: modes.includes(saved) ? saved : 'off',
  clarity: stored('glass-clarity', 55, 90),
  round: stored('corner-round', 100, 200),
});

function paint() {
  const { style } = document.documentElement;
  if (glass.mode === 'full') style.setProperty('--solid', (100 - glass.clarity) / 100);
  else style.removeProperty('--solid');
  style.setProperty('--round', glass.round / 100);
}

async function apply(mode) {
  const root = document.documentElement;
  if (mode === 'off') delete root.dataset.glass;
  else root.dataset.glass = mode;
  paint();

  try {
    const win = getCurrentWindow();
    if (mode === 'full') await win.setEffects({ effects: [Effect.Acrylic] });
    else await win.clearEffects();
  } catch (error) {
    console.warn('window effects', error);
  }
}

export function setGlass(mode) {
  glass.mode = mode;
  localStorage.setItem('glass', mode);
  apply(mode);
}

export function setClarity(value) {
  glass.clarity = value;
  localStorage.setItem('glass-clarity', value);
  paint();
}

export function setRound(value) {
  glass.round = value;
  localStorage.setItem('corner-round', value);
  paint();
}

apply(glass.mode);
