export const app = $state({
  ready: false,
  view: 'home',
  homeTab: 'welcome',
  crash: null,
  dialog: null,
  settings: null,
  accounts: [],
  selected_account: null,
  instances: [],
  selected_instance: null,
  total_ram_mb: 0,
  root: '',
  states: {},
  progress: { stage: '', done: 0, total: 0 },
  skin: null,
  cape: null,
  toasts: [],
});

export const current = () => app.instances.find((i) => i.id === app.selected_instance) ?? app.instances[0];
export const account = () => app.accounts.find((a) => a.uuid === app.selected_account);

let nextToast = 1;
export function toast(text, kind = 'info') {
  const id = nextToast++;
  app.toasts.push({ id, text, kind });
  setTimeout(() => {
    app.toasts = app.toasts.filter((t) => t.id !== id);
  }, kind === 'error' ? 7000 : 3500);
}
