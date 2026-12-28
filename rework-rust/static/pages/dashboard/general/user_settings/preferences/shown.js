// The preferences tab, as what the browser keeps says it: the server knows nothing of it
// but the language.
import { showCustomTheme } from './custom_theme.js';
import { control, filled, looks, tab } from './tab.js';

export function desktopPermission() {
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
const shownZone = () => (tab.prefs.timezone !== 'auto' && isZone(tab.prefs.timezone) ? tab.prefs.timezone : browserZone());

const FALLBACK_ZONES = [
  'UTC', 'Europe/Paris', 'Europe/London', 'Europe/Lisbon', 'Europe/Brussels', 'Europe/Madrid', 'Europe/Berlin',
  'Europe/Zurich', 'America/Montreal', 'America/New_York', 'Africa/Casablanca', 'Indian/Reunion',
];

export function fillZones() {
  const select = tab.root.querySelector('select[name="timezone"]');
  let zones = FALLBACK_ZONES;
  try {
    zones = Intl.supportedValuesOf('timeZone');
  } catch {
    // An old browser: the short list.
  }
  // Some browsers leave `UTC` out, and a saved alias may be in no list.
  const all = [...new Set([...zones, 'UTC', shownZone()])].sort((a, b) => a.localeCompare(b));
  select.options[0].textContent = filled(tab.said.us_timezone_auto, { zone: browserZone() });
  select.append(...all.map((zone) => new Option(zone.replaceAll('_', ' '), zone)));
}

function describe(row, text) {
  row.querySelector('.list-row__description').textContent = text;
}

export function show() {
  const theme = looks.themeId();
  for (const button of tab.root.querySelectorAll('[data-picks-theme]')) {
    button.setAttribute('aria-pressed', String(button.dataset.picksTheme === theme));
  }
  for (const button of tab.root.querySelectorAll('[data-picks-accent]')) {
    button.setAttribute('aria-pressed', String(button.dataset.picksAccent === tab.prefs.accentColor));
  }
  for (const name of ['compactMode', 'animationsEnabled', 'showPlanCrowns', 'seasonalSkin', 'soundNotifications', 'showOnlineStatus']) {
    control(name).checked = tab.prefs[name] === true;
  }
  // On without the browser's leave, the switch would do nothing.
  const permission = desktopPermission();
  const desktop = control('desktopNotifications');
  desktop.checked = tab.prefs.desktopNotifications === true && permission === 'granted';
  describe(desktop.closest('.list-row'), permission === 'denied' ? tab.said.us_notif_blocked_hint : tab.said.us_desktop_notif_desc);
  tab.root.querySelector('[data-sound-previews]').hidden = tab.prefs.soundNotifications !== true;

  for (const name of ['language', 'dateFormat', 'sidebarBehavior']) {
    for (const radio of tab.root.querySelectorAll(`input[type="radio"][name="${name}"]`)) radio.checked = radio.value === tab.prefs[name];
  }
  for (const row of tab.root.querySelectorAll('[data-describes]')) {
    const text = JSON.parse(row.dataset.descriptions)[tab.prefs[row.dataset.describes]];
    describe(row, text ?? '');
  }
  const zones = tab.root.querySelector('select[name="timezone"]');
  zones.value = tab.prefs.timezone ?? 'auto';
  if (zones.selectedIndex < 0) zones.value = 'auto';
  describe(zones.closest('.list-row'), filled(tab.said.us_timezone_desc, { zone: shownZone() }));

  showCustomTheme();
}

/** The swatches of the themes and of the accents: `theme.js` knows the colors. */
export function paintChoices() {
  for (const button of tab.root.querySelectorAll('[data-picks-theme]')) {
    button.hidden = !looks.isOffered(button.dataset.picksTheme);
    const preview = looks.PRESETS[button.dataset.picksTheme]?.preview;
    if (!preview) continue;
    button.style.setProperty('--us-bg', preview[0]);
    button.style.setProperty('--us-surface', preview[1]);
    button.style.setProperty('--us-text', preview[2]);
  }
  for (const button of tab.root.querySelectorAll('[data-picks-accent]')) {
    button.style.setProperty('--us-accent', looks.ACCENTS[button.dataset.picksAccent].hex);
  }
}
