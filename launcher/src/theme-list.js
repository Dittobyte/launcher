// The names and sample colours of the themes (look-model.js) for the picker in the top bar and the launcher settings.
import { t } from './i18n.js';

/** Every theme in the picker's order: id, name, and what the picker shows: background, panel, main button. */
export const themes = () => [
  { id: 'ocean', name: t('Ocean'), colours: ['#0a1d2a', '#1d4258', '#5fcbff'] },
  { id: 'graphite', name: t('Graphite'), colours: ['#17181b', '#35383f', '#ff8552'] },
  { id: 'meadow', name: t('Meadow'), colours: ['#0b211d', '#20473e', '#7ee8c1'] },
  { id: 'midnight', name: t('Midnight'), colours: ['#0f1629', '#27355c', '#ffbe55'] },
  { id: 'violet', name: t('Violet'), colours: ['#171230', '#392d6b', '#b9a0ff'] },
  { id: 'berry', name: t('Berry'), colours: ['#240f1a', '#52273f', '#ff7fa8'] },
  { id: 'plum', name: t('Plum'), colours: ['#1f0e1b', '#45233e', '#ff8552'] },
  { id: 'daylight', name: t('Daylight'), colours: ['#e9e2d4', '#ffffff', '#0f7a5c'] },
  { id: 'toybox', name: t('Toybox'), colours: ['#2b2470', '#5a50c4', '#ffcf3f'] },
  { id: 'sticker', name: t('Sticker book'), colours: ['#ffe08a', '#ffffff', '#ff7d6e'] },
  { id: 'arcade', name: t('Arcade'), colours: ['#120a2e', '#35206e', '#c23cd0'] },
  { id: 'classic', name: t('Classic'), colours: ['#2f7fb5', '#1f4d3c', '#7ee8c1'] },
];
