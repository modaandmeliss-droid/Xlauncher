import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

const saved = Number.parseInt(localStorage.getItem('window-round'), 10);
export const corners = $state({ radius: saved >= 0 && saved <= 40 ? saved : 8, frosted: false });

function paint(radius) {
  document.documentElement.style.setProperty('--corner', `${corners.frosted ? 0 : radius}px`);
}

async function apply() {
  try {
    const maximized = await getCurrentWindow().isMaximized();
    paint(maximized ? 0 : corners.radius);
    await invoke('set_corners', { radius: corners.radius, system: corners.frosted });
  } catch (error) {
    console.warn('window corners', error);
  }
}

export function setRadius(value) {
  corners.radius = value;
  localStorage.setItem('window-round', value);
  paint(value);
  apply();
}

export function setFrosted(value) {
  corners.frosted = value;
  apply();
}

async function watch() {
  try {
    await getCurrentWindow().onResized(apply);
  } catch (error) {
    console.warn('window corners', error);
  }
}

paint(corners.radius);
apply();
watch();
