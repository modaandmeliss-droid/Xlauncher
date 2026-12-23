export const snow = $state({ enabled: localStorage.getItem('snow') !== 'off' });

export function setSnow(enabled) {
  snow.enabled = enabled;
  localStorage.setItem('snow', enabled ? 'on' : 'off');
}
