import { app, current } from './state.svelte.js';
import { t } from './i18n.svelte.js';

export const phaseOf = () => app.states[current()?.id] ?? 'idle';

export const percent = () =>
  app.progress.total ? Math.round((app.progress.done * 100) / app.progress.total) : 0;

export function stageText() {
  const labels = {
    resolve: t('stageResolve'),
    download: t('stageDownload', { pct: percent() }),
    mods: t('stageMods'),
    launch: t('stageLaunch'),
  };
  return labels[app.progress.stage] ?? t('stageResolve');
}
