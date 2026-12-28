// What the member picks: kept by the browser, applied at once by `kotboLooks`
// (`theme.js`), and saved on the server for their other devices.
import { show } from './shown.js';
import { keep, looks, tab } from './tab.js';

const YEAR = 365 * 24 * 60 * 60;

/** Settled once the last save is answered. */
let saving = Promise.resolve();

/** The looks follow the member on their other devices: the hidden form of the tab. */
function saveOnServer() {
  const form = tab.root.querySelector('[data-looks]');
  const theme = looks.themeId();
  const { accentColor, sidebarBehavior, timezone, compactMode } = tab.prefs;
  const values = {
    themeId: theme,
    customTheme: theme === 'custom' ? JSON.stringify(looks.customColors()) : '',
    accentColor,
    sidebarBehavior,
    timezone: timezone === 'auto' ? '' : timezone,
  };
  for (const [name, value] of Object.entries(values)) form.elements[name].value = value ?? '';
  // As a box: one that is off isn't sent.
  form.elements.compactMode.disabled = compactMode !== true;
  form.requestSubmit();
  // After: the request this one replaces, if any, has just ended.
  saving = new Promise((settle) => { form.addEventListener('htmx:afterRequest', settle, { once: true }); });
}

/** Keeps `id` as the theme, and as the one of its mode for the light and dark
 * switch of the Svelte dashboard. */
function keepTheme(id) {
  keep('kotbo_theme', id);
  keep('kotbo_theme_preferred', { light: 'light', dark: 'dark', ...looks.kept('kotbo_theme_preferred'), [looks.modeOf(id)]: id });
}

/** Several at once, by name. */
export function setAll(values) {
  // The account menu changes the theme without this page knowing.
  Object.assign(tab.prefs, { theme: looks.themeId(), ...values });
  if ('theme' in values) keepTheme(values.theme);
  keep('kotbo_prefs', tab.prefs);
  looks.apply();
  saveOnServer();
  show();
}

export const set = (key, value) => setAll({ [key]: value });

/** The language is the server's to write: the page comes back in it. */
export function openInLanguage(language) {
  if (language !== 'fr' && language !== 'en') return;
  tab.prefs.language = language;
  keep('kotbo_prefs', tab.prefs);
  const secure = location.protocol === 'https:' ? '; secure' : '';
  document.cookie = `lang=${language}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
  keep('PARAGLIDE_LOCALE', language);
  // Leaving gives up what is being saved.
  saving.then(() => location.reload());
}
