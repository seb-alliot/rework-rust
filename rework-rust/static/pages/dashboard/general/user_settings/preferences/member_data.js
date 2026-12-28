// The preferences as a file, saved and read again, and all of them as they were at first.
import { notices } from 'kotbo/notices';
import { saveFile } from 'kotbo/save-file';
import { openInLanguage, set, setAll } from './choices.js';
import { show } from './shown.js';
import { DEFAULTS, control, looks, tab } from './tab.js';

/** Kept in a cookie the server reads: the switch is a form of its own, sent as it changes. */
function expandLogs(on) {
  const box = control('expand');
  if (box.checked === on) return;
  box.checked = on;
  box.dispatchEvent(new Event('change', { bubbles: true }));
}

export function exportPreferences() {
  saveFile('kotbo-user-preferences.json', JSON.stringify({ ...tab.prefs, logsExpandAll: control('expand').checked }, null, 2), 'application/json');
  notices.success(tab.said.us_export_started);
}

export async function importPreferences(input) {
  const file = input.files[0];
  if (!file) return;
  try {
    const imported = JSON.parse(await file.text());
    const isTheme = (id) => id === 'custom' || id in looks.PRESETS;
    const picked = {};
    for (const key of Object.keys(DEFAULTS)) {
      if (key === 'language' || !(key in imported)) continue;
      // A theme nobody knows would be kept, and never shown.
      if (key !== 'theme' || isTheme(imported.theme)) picked[key] = imported[key];
    }
    setAll(picked);
    if ('logsExpandAll' in imported) expandLogs(imported.logsExpandAll === true);
    tab.isCustomOpen = looks.themeId() === 'custom';
    show();
    notices.success(tab.said.us_import_success);
    if ('language' in imported && imported.language !== tab.prefs.language) openInLanguage(imported.language);
  } catch {
    notices.error(tab.said.us_import_invalid);
  } finally {
    input.value = '';
  }
}

export function reset() {
  const language = tab.prefs.language;
  tab.prefs = { ...DEFAULTS, language };
  tab.isCustomOpen = false;
  expandLogs(false);
  set('theme', DEFAULTS.theme);
  notices.success(tab.said.us_reset_done);
  if (language !== DEFAULTS.language) openInLanguage(DEFAULTS.language);
}
