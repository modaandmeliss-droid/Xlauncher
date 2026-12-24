import { Effect, getCurrentWindow } from '@tauri-apps/api/window';
import '../glass.css';

export const modes = ['full', 'medium', 'off'];

const saved = localStorage.getItem('glass');
export const glass = $state({ mode: modes.includes(saved) ? saved : 'off' });

async function apply(mode) {
  const root = document.documentElement;
  if (mode === 'off') delete root.dataset.glass;
  else root.dataset.glass = mode;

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

apply(glass.mode);
