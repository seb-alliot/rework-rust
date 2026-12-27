// The preferences tab. What the member picks is kept by the browser under the
// keys of the Svelte dashboard, applied at once by `kotboLooks` (`theme.js`),
// and the looks are saved on the server for their other devices.
import { showColor } from 'kotbo/color-picker';
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { contrast } from '../../../../shared/contrast.js';

// Those of the tab shown: htmx draws it again.
let root;
let said;
const looks = window.kotboLooks;
const YEAR = 365 * 24 * 60 * 60;
/** What a text needs, and what a button or an icon does. */
const TEXT_LEAST = 4.5;
const CONTROL_LEAST = 3;
const NOTIFICATION_ICON = '/icons/icon-192.png';

const DEFAULTS = {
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

/** Until an accent is picked, the dashboard keeps the one of its styles. */
function read() {
  const saved = looks.kept('kotbo_prefs');
  return { ...DEFAULTS, accentColor: undefined, ...saved, language: root.dataset.language, theme: looks.themeId() };
}

let prefs;
let customColors;
let isCustomOpen;

function keep(key, value) {
  try {
    localStorage.setItem(key, typeof value === 'string' ? value : JSON.stringify(value));
  } catch {
    // Storage refused: the choice lasts as long as the page.
  }
}

// ── Saving ───────────────────────────────────────────────────────────────────

/** The looks follow the member on their other devices. */
function saveOnServer() {
  const theme = looks.themeId();
  send('PUT', `${root.dataset.api}/user-settings`, {
    themeId: theme,
    ...(theme === 'custom' && { customTheme: looks.customColors() }),
    accentColor: prefs.accentColor,
    sidebarBehavior: prefs.sidebarBehavior,
    compactMode: prefs.compactMode,
    timezone: prefs.timezone === 'auto' ? null : prefs.timezone,
  }).catch((error) => console.warn('Failed to sync preferences to database:', error));
}

/** Keeps `id` as the theme, and as the one of its mode for the light and dark
 * switch of the Svelte dashboard. */
function keepTheme(id) {
  keep('kotbo_theme', id);
  keep('kotbo_theme_preferred', { light: 'light', dark: 'dark', ...looks.kept('kotbo_theme_preferred'), [looks.modeOf(id)]: id });
}

function set(key, value) {
  // The account menu changes the theme without this page knowing.
  if (key !== 'theme') prefs.theme = looks.themeId();
  prefs[key] = value;
  if (key === 'theme') keepTheme(value);
  keep('kotbo_prefs', prefs);
  looks.apply();
  saveOnServer();
  show();
}

/** The language is the server's to write: the page comes back in it. */
function openInLanguage(language) {
  if (language !== 'fr' && language !== 'en') return;
  prefs.language = language;
  keep('kotbo_prefs', prefs);
  const secure = location.protocol === 'https:' ? '; secure' : '';
  document.cookie = `lang=${language}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
  keep('PARAGLIDE_LOCALE', language);
  location.reload();
}

// ── Showing ──────────────────────────────────────────────────────────────────

const control = (name) => root.querySelector(`input[type="checkbox"][name="${name}"]`);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);

function desktopPermission() {
  return 'Notification' in window ? Notification.permission : 'unsupported';
}

function browserZone() {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || 'Europe/Paris';
  } catch {
    return 'Europe/Paris';
  }
}

function isZone(zone) {
  if (typeof zone !== 'string' || !zone.trim()) return false;
  try {
    new Intl.DateTimeFormat('en-US', { timeZone: zone });
    return true;
  } catch {
    return false;
  }
}

/** The zone the statistics are read in: the picked one, else the browser's. */
const shownZone = () => (prefs.timezone !== 'auto' && isZone(prefs.timezone) ? prefs.timezone : browserZone());

const FALLBACK_ZONES = [
  'UTC', 'Europe/Paris', 'Europe/London', 'Europe/Lisbon', 'Europe/Brussels', 'Europe/Madrid', 'Europe/Berlin',
  'Europe/Zurich', 'America/Montreal', 'America/New_York', 'Africa/Casablanca', 'Indian/Reunion',
];

function fillZones() {
  const select = root.querySelector('select[name="timezone"]');
  let zones = FALLBACK_ZONES;
  try {
    zones = Intl.supportedValuesOf('timeZone');
  } catch {
    // An old browser: the short list.
  }
  // Some browsers leave `UTC` out, and a saved alias may be in no list.
  const all = [...new Set([...zones, 'UTC', shownZone()])].sort((a, b) => a.localeCompare(b));
  select.options[0].textContent = filled(said.us_timezone_auto, { zone: browserZone() });
  select.append(...all.map((zone) => new Option(zone.replaceAll('_', ' '), zone)));
}

function describe(row, text) {
  row.querySelector('.list-row__description').textContent = text;
}

function show() {
  const theme = looks.themeId();
  for (const button of root.querySelectorAll('[data-picks-theme]')) {
    button.setAttribute('aria-pressed', String(button.dataset.picksTheme === theme));
  }
  for (const button of root.querySelectorAll('[data-picks-accent]')) {
    button.setAttribute('aria-pressed', String(button.dataset.picksAccent === prefs.accentColor));
  }
  for (const name of ['compactMode', 'animationsEnabled', 'showPlanCrowns', 'seasonalSkin', 'soundNotifications', 'showOnlineStatus']) {
    control(name).checked = prefs[name] === true;
  }
  // On without the browser's leave, the switch would do nothing.
  const permission = desktopPermission();
  const desktop = control('desktopNotifications');
  desktop.checked = prefs.desktopNotifications === true && permission === 'granted';
  describe(desktop.closest('.list-row'), permission === 'denied' ? said.us_notif_blocked_hint : said.us_desktop_notif_desc);
  root.querySelector('[data-sound-previews]').hidden = prefs.soundNotifications !== true;

  for (const name of ['language', 'dateFormat', 'sidebarBehavior']) {
    for (const radio of root.querySelectorAll(`input[type="radio"][name="${name}"]`)) radio.checked = radio.value === prefs[name];
  }
  for (const row of root.querySelectorAll('[data-describes]')) {
    const text = JSON.parse(row.dataset.descriptions)[prefs[row.dataset.describes]];
    describe(row, text ?? '');
  }
  const zones = root.querySelector('select[name="timezone"]');
  zones.value = prefs.timezone ?? 'auto';
  if (zones.selectedIndex < 0) zones.value = 'auto';
  describe(zones.closest('.list-row'), filled(said.us_timezone_desc, { zone: shownZone() }));

  showCustomTheme();
}

function showCustomTheme() {
  const editor = root.querySelector('[data-custom-theme]');
  editor.hidden = !isCustomOpen;
  for (const button of editor.querySelectorAll('[data-custom-mode]')) {
    button.setAttribute('aria-pressed', String(button.dataset.customMode === customColors.mode));
  }
  for (const input of editor.querySelectorAll('input[data-path]')) showColor(input, customColors[input.dataset.path]);
  const preview = editor.querySelector('[data-custom-preview]');
  preview.style.setProperty('--us-bg', customColors.background);
  preview.style.setProperty('--us-surface', customColors.surfaceContainer);
  preview.style.setProperty('--us-text', customColors.text);
  showContrasts(editor.querySelector('[data-contrasts]'));
}

/** Judges the colors being picked, before they are applied, and the accent on them. */
function showContrasts(status) {
  const vars = looks.customVars(customColors);
  const ground = vars['--background'];
  const pairs = [
    ['text', vars['--on-surface'], ground, TEXT_LEAST],
    ['panel', vars['--on-surface'], vars['--surface-container'], TEXT_LEAST],
    ['secondary', vars['--on-surface-variant'], ground, TEXT_LEAST],
    ['accent', looks.ACCENTS[prefs.accentColor ?? DEFAULTS.accentColor]?.[customColors.mode]?.[0], ground, CONTROL_LEAST],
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
    if (isLow[name]) line.querySelector('span').textContent = filled(said[`us_contrast_${name}`], { ratio: shown(ratio), min: shown(least) });
  }
  const hasLow = Object.values(isLow).includes(true);
  status.classList.toggle('us-contrasts--low', hasLow);
  status.querySelector('[data-contrasts-low]').hidden = !hasLow;
  status.querySelector('[data-contrasts-good]').hidden = hasLow;
}

/** The swatches of the themes and of the accents: `theme.js` knows the colors. */
function paintChoices() {
  for (const button of root.querySelectorAll('[data-picks-theme]')) {
    button.hidden = !looks.isOffered(button.dataset.picksTheme);
    const preview = looks.PRESETS[button.dataset.picksTheme]?.preview;
    if (!preview) continue;
    button.style.setProperty('--us-bg', preview[0]);
    button.style.setProperty('--us-surface', preview[1]);
    button.style.setProperty('--us-text', preview[2]);
  }
  for (const button of root.querySelectorAll('[data-picks-accent]')) {
    button.style.setProperty('--us-accent', looks.ACCENTS[button.dataset.picksAccent].hex);
  }
}

// ── Themes ───────────────────────────────────────────────────────────────────

function pickTheme(id) {
  isCustomOpen = id === 'custom';
  set('theme', id);
}

function applyCustomTheme() {
  keep('kotbo_custom_theme', customColors);
  set('theme', 'custom');
}

// ── Notifications ────────────────────────────────────────────────────────────

/** Asks `notification_sounds.js` for the sound of `tone`; whether it went out. */
function play(tone) {
  const event = new CustomEvent('kotbo:play-sound', { detail: { tone, played: false } });
  document.dispatchEvent(event);
  return event.detail.played;
}

/** The browser only shows its question on a click. */
async function askDesktopPermission() {
  const current = desktopPermission();
  if (current !== 'default') return current;
  try {
    return await Notification.requestPermission();
  } catch {
    return desktopPermission();
  }
}

/** Says why the notifications can't be shown; whether they can. */
function isAllowed(permission) {
  if (permission === 'unsupported') notices.warning(said.us_notif_unavailable);
  else if (permission !== 'granted') notices.error(said.us_notif_denied);
  return permission === 'granted';
}

async function toggleNotifications(name, on) {
  if (name === 'desktopNotifications' && on && !isAllowed(await askDesktopPermission())) return show();
  set(name, on);
  // Without it, turning the sound on is heard by nobody.
  if (name === 'soundNotifications' && on) play('INFO');
}

/** Through the service worker when there is one: the only way on Android. */
async function notify(title, options) {
  try {
    const registration = await navigator.serviceWorker?.getRegistration();
    if (registration?.active) return await registration.showNotification(title, options);
  } catch {
    // The constructor below.
  }
  try {
    new Notification(title, options);
  } catch {
    // Nothing more to try.
  }
}

async function testNotifications() {
  const permission = await askDesktopPermission();
  const played = prefs.soundNotifications === true && play('INFO');
  if (permission === 'granted') {
    await notify('Kotbo', {
      body: said.us_notif_preview_body,
      icon: NOTIFICATION_ICON,
      badge: NOTIFICATION_ICON,
      tag: 'kotbo-notif-summary',
      renotify: true,
      // The system keeps quiet when our sound went out, or when sounds are off.
      silent: played || prefs.soundNotifications !== true,
    });
  }
  show();
  if (isAllowed(permission)) notices.success(said.us_notif_preview_sent);
}

// ── The logs ─────────────────────────────────────────────────────────────────

/** Kept in a cookie the server reads: the switch is a form of its own, sent as it changes. */
function expandLogs(on) {
  const box = control('expand');
  if (box.checked === on) return;
  box.checked = on;
  box.dispatchEvent(new Event('change', { bubbles: true }));
}

// ── The member's data ────────────────────────────────────────────────────────

function exportPreferences() {
  const url = URL.createObjectURL(new Blob([JSON.stringify({ ...prefs, logsExpandAll: control('expand').checked }, null, 2)], { type: 'application/json' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = 'kotbo-user-preferences.json';
  link.click();
  URL.revokeObjectURL(url);
  notices.success(said.us_export_started);
}

async function importPreferences(input) {
  const file = input.files[0];
  if (!file) return;
  try {
    const imported = JSON.parse(await file.text());
    const isTheme = (id) => id === 'custom' || id in looks.PRESETS;
    for (const key of Object.keys(DEFAULTS)) {
      if (key === 'language' || !(key in imported)) continue;
      // A theme nobody knows would be kept, and never shown.
      if (key !== 'theme' || isTheme(imported.theme)) set(key, imported[key]);
    }
    if ('logsExpandAll' in imported) expandLogs(imported.logsExpandAll === true);
    isCustomOpen = looks.themeId() === 'custom';
    show();
    notices.success(said.us_import_success);
    if ('language' in imported && imported.language !== prefs.language) openInLanguage(imported.language);
  } catch {
    notices.error(said.us_import_invalid);
  } finally {
    input.value = '';
  }
}

function reset() {
  const language = prefs.language;
  prefs = { ...DEFAULTS, language };
  isCustomOpen = false;
  expandLogs(false);
  set('theme', DEFAULTS.theme);
  notices.success(said.us_reset_done);
  if (language !== DEFAULTS.language) openInLanguage(DEFAULTS.language);
}

// ── What the member does ─────────────────────────────────────────────────────

function goToSection(id) {
  const isSmooth = prefs.animationsEnabled !== false && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.getElementById(id)?.scrollIntoView({ behavior: isSmooth ? 'smooth' : 'auto', block: 'start' });
}

function clicked({ target }) {
  const button = target.closest('button');
  if (!button) return;
  const { section, picksTheme, picksAccent, customMode, plays } = button.dataset;
  if (section) goToSection(section);
  else if (picksTheme) pickTheme(picksTheme);
  else if (picksAccent) {
    set('accentColor', picksAccent);
  } else if (customMode) {
    customColors.mode = customMode;
    applyCustomTheme();
  } else if (plays) play(plays);
  else if ('closesCustom' in button.dataset) {
    isCustomOpen = false;
    showCustomTheme();
  } else if ('appliesCustom' in button.dataset) applyCustomTheme();
  else if ('opensShortcuts' in button.dataset) window.dispatchEvent(new CustomEvent('open-keyboard-shortcuts'));
  else if ('testsNotifications' in button.dataset) testNotifications();
  else if ('exports' in button.dataset) exportPreferences();
  else if ('imports' in button.dataset) root.querySelector('[data-imported]').click();
  else if ('resets' in button.dataset) reset();
}

function typed({ target }) {
  if (!target.closest('[data-custom-theme]') || !target.dataset.path) return;
  customColors[target.dataset.path] = target.value;
  showCustomTheme();
}

function changed({ target }) {
  // The families of notifications and the logs have forms of their own.
  if (target.closest('form')) return;
  if ('imported' in target.dataset) importPreferences(target);
  else if (target.name === 'soundNotifications' || target.name === 'desktopNotifications') toggleNotifications(target.name, target.checked);
  else if (target.name === 'language') openInLanguage(target.value);
  else if (target.type === 'checkbox' || target.type === 'radio' || target.name === 'timezone') {
    set(target.name, target.type === 'checkbox' ? target.checked : target.value);
  }
}

// Another tab of the dashboard changed them.
addEventListener('storage', ({ key }) => {
  if (!root?.isConnected) return;
  if (key !== 'kotbo_prefs' && key !== 'kotbo_theme' && key !== 'kotbo_custom_theme') return;
  prefs = read();
  customColors = looks.customColors();
  looks.apply();
  show();
});

function dress(page) {
  const found = page.querySelector('[data-preferences]');
  if (!found || found === root) return;
  root = found;
  said = JSON.parse(root.dataset.said);
  prefs = read();
  customColors = looks.customColors();
  isCustomOpen = prefs.theme === 'custom';
  root.addEventListener('click', clicked);
  root.addEventListener('input', typed);
  root.addEventListener('change', changed);
  paintChoices();
  fillZones();
  show();
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));
