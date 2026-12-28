// The colors of a custom theme, being picked: their preview, and whether they can be read.
import { showColor } from 'kotbo/color-picker';
import { contrast } from '../../../../../shared/look/contrast.js';
import { DEFAULTS, filled, looks, tab } from './tab.js';

/** What a text needs, and what a button or an icon does. */
const TEXT_LEAST = 4.5;
const CONTROL_LEAST = 3;

export function showCustomTheme() {
  const editor = tab.root.querySelector('[data-custom-theme]');
  editor.hidden = !tab.isCustomOpen;
  for (const button of editor.querySelectorAll('[data-custom-mode]')) {
    button.setAttribute('aria-pressed', String(button.dataset.customMode === tab.customColors.mode));
  }
  for (const input of editor.querySelectorAll('input[data-path]')) showColor(input, tab.customColors[input.dataset.path]);
  const preview = editor.querySelector('[data-custom-preview]');
  preview.style.setProperty('--us-bg', tab.customColors.background);
  preview.style.setProperty('--us-surface', tab.customColors.surfaceContainer);
  preview.style.setProperty('--us-text', tab.customColors.text);
  showContrasts(editor.querySelector('[data-contrasts]'));
}

/** Judges the colors being picked, before they are applied, and the accent on them. */
function showContrasts(status) {
  const vars = looks.customVars(tab.customColors);
  const ground = vars['--background'];
  const pairs = [
    ['text', vars['--on-surface'], ground, TEXT_LEAST],
    ['panel', vars['--on-surface'], vars['--surface-container'], TEXT_LEAST],
    ['secondary', vars['--on-surface-variant'], ground, TEXT_LEAST],
    ['accent', looks.ACCENTS[tab.prefs.accentColor ?? DEFAULTS.accentColor]?.[tab.customColors.mode]?.[0], ground, CONTROL_LEAST],
  ];
  const isColor = (code) => /^#[0-9a-f]{6}$/i.test(code);
  // Rounded down: 4.46 shown as 4.5 would seem to reach the 4.5 it misses.
  const shown = (ratio) => new Intl.NumberFormat(document.documentElement.lang, { maximumFractionDigits: 1 }).format(Math.floor(ratio * 10) / 10);
  const isLow = {};
  for (const [name, front, back, least] of pairs) {
    const ratio = isColor(front) && isColor(back) ? contrast(front, back) : Infinity;
    isLow[name] = ratio < least;
    const line = status.querySelector(`[data-contrast="${name}"]`);
    line.hidden = !isLow[name];
    if (isLow[name]) line.querySelector('span').textContent = filled(tab.said[`us_contrast_${name}`], { ratio: shown(ratio), min: shown(least) });
  }
  const hasLow = Object.values(isLow).includes(true);
  status.classList.toggle('us-contrasts--low', hasLow);
  status.querySelector('[data-contrasts-low]').hidden = !hasLow;
  status.querySelector('[data-contrasts-good]').hidden = hasLow;
}
