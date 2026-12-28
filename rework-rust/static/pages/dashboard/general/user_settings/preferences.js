// The preferences tab. What the member picks is kept by the browser: nothing here is
// drawn from the server but the language, the logs and the families of notifications,
// which have forms of their own.
import { onPart } from 'kotbo/page';
import { openInLanguage, set } from './preferences/choices.js';
import { showCustomTheme } from './preferences/custom_theme.js';
import { exportPreferences, importPreferences, reset } from './preferences/member_data.js';
import { play, testNotifications, toggleNotifications } from './preferences/notifications.js';
import { fillZones, paintChoices, show } from './preferences/shown.js';
import { keep, looks, read, tab } from './preferences/tab.js';

function pickTheme(id) {
  tab.isCustomOpen = id === 'custom';
  set('theme', id);
}

function applyCustomTheme() {
  keep('kotbo_custom_theme', tab.customColors);
  set('theme', 'custom');
}

function goToSection(id) {
  const isSmooth = tab.prefs.animationsEnabled !== false && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.getElementById(id)?.scrollIntoView({ behavior: isSmooth ? 'smooth' : 'auto', block: 'start' });
}

function clicked({ target }) {
  const button = target.closest('button');
  if (!button) return;
  const { section, picksTheme, picksAccent, customMode, plays } = button.dataset;
  if (section) goToSection(section);
  else if (picksTheme) pickTheme(picksTheme);
  else if (picksAccent) set('accentColor', picksAccent);
  else if (customMode) {
    tab.customColors.mode = customMode;
    applyCustomTheme();
  } else if (plays) play(plays);
  else if ('closesCustom' in button.dataset) {
    tab.isCustomOpen = false;
    showCustomTheme();
  } else if ('appliesCustom' in button.dataset) applyCustomTheme();
  else if ('opensShortcuts' in button.dataset) window.dispatchEvent(new CustomEvent('open-keyboard-shortcuts'));
  else if ('testsNotifications' in button.dataset) testNotifications();
  else if ('exports' in button.dataset) exportPreferences();
  else if ('imports' in button.dataset) tab.root.querySelector('[data-imported]').click();
  else if ('resets' in button.dataset) reset();
}

function typed({ target }) {
  if (!target.closest('[data-custom-theme]') || !target.dataset.path) return;
  tab.customColors[target.dataset.path] = target.value;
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
  if (!tab.root?.isConnected) return;
  if (key !== 'kotbo_prefs' && key !== 'kotbo_theme' && key !== 'kotbo_custom_theme') return;
  tab.prefs = read();
  tab.customColors = looks.customColors();
  looks.apply();
  show();
});

onPart('[data-preferences]', (root) => {
  if (root === tab.root) return;
  tab.root = root;
  tab.said = JSON.parse(root.dataset.said);
  tab.prefs = read();
  tab.customColors = looks.customColors();
  tab.isCustomOpen = tab.prefs.theme === 'custom';
  root.addEventListener('click', clicked);
  root.addEventListener('input', typed);
  root.addEventListener('change', changed);
  // Said to nobody when it fails: the browser keeps them all the same.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    root.querySelector('[data-looks]').addEventListener(type, (event) => {
      event.stopPropagation();
      console.warn('Failed to sync preferences to database:', event.detail.xhr?.status);
    });
  }
  paintChoices();
  fillZones();
  show();
});
