import { invoke } from '@tauri-apps/api/core';
import { app, toast } from './state.svelte.js';

const texts = {
  uk: { check: 'Перевірити оновлення', install: 'Оновити до', busy: 'Завантаження…', latest: 'У тебе остання версія' },
  ru: { check: 'Проверить обновления', install: 'Обновить до', busy: 'Загрузка…', latest: 'У тебя последняя версия' },
  en: { check: 'Check for updates', install: 'Update to', busy: 'Downloading…', latest: 'You have the latest version' },
};

export const updateText = () => texts[app.settings.language] ?? texts.en;

export const update = $state({ version: null, busy: false });

export async function checkUpdate({ manual = false } = {}) {
  try {
    update.version = await invoke('check_update');
    if (manual && !update.version) toast(updateText().latest);
  } catch (error) {
    if (manual) toast(String(error), 'error');
    else console.warn('update check', error);
  }
}

export async function installUpdate() {
  update.busy = true;
  try {
    await invoke('install_update');
  } catch (error) {
    toast(String(error), 'error');
    update.busy = false;
  }
}
