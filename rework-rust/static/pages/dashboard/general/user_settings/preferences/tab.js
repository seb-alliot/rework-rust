// What the preferences tab is made from: what the browser keeps, under the keys of the
// Svelte dashboard, and the tab itself, which htmx draws again.
export const looks = window.kotboLooks;

export const DEFAULTS = {
  theme: 'dark',
  language: 'fr',
  sidebarBehavior: 'auto',
  compactMode: false,
  soundNotifications: false,
  desktopNotifications: false,
  dateFormat: 'relative',
  accentColor: 'violet',
  animationsEnabled: true,
  showOnlineStatus: true,
  showPlanCrowns: true,
  seasonalSkin: true,
  timezone: 'auto',
};

/** The tab shown: its `root`, its texts (`said`), what the member picked (`prefs`), and
 * the custom theme being made (`customColors`, `isCustomOpen`). */
export const tab = {};

/** Until an accent is picked, the dashboard keeps the one of its styles. */
export function read() {
  const saved = looks.kept('kotbo_prefs');
  return { ...DEFAULTS, accentColor: undefined, ...saved, language: tab.root.dataset.language, theme: looks.themeId() };
}

/** `text` with its `{values}`. */
export const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);

export const control = (name) => tab.root.querySelector(`input[type="checkbox"][name="${name}"]`);

export function keep(key, value) {
  try {
    localStorage.setItem(key, typeof value === 'string' ? value : JSON.stringify(value));
  } catch {
    // Storage refused: the choice lasts as long as the page.
  }
}
