// The form of the drops: what its fields show of one another, which tabs were
// edited, and what is sent of it.
import { KINDS, enabledModes, fill, follow, form, isWaiting, partOf, root, settingsOf, sharedSettings, shownTab, stateOf, tabOf } from './form_state.js';

const TAB = `kotbo_drops_tab:${location.pathname}`;
const said = JSON.parse(document.getElementById('drops-status').dataset.said);
const changed = () => root.dispatchEvent(new Event('drops:changed'));
/** Tells the scripts of the form that `field` was written by another one. */
const written = (field, type = 'input') => field.dispatchEvent(new Event(type, { bubbles: true }));

// A way to claim that is off keeps its amounts, greyed.
function showModes(part) {
  for (const mode of part.querySelectorAll('[data-mode]')) {
    mode.querySelector('.drops-mode__fields').inert = !mode.querySelector('.toggle').checked;
  }
}

// The wait has no field of its own: no message asked is the wait turned off.
function setWait(part, isOn) {
  const { kind } = part.dataset;
  const [messages, minutes] = [form.elements[`${kind}-messages`], form.elements[`${kind}-window`]];
  if (isOn) {
    const slider = part.querySelector('input[data-steps]');
    const usual = JSON.parse(slider.dataset.steps)[slider.closest('[data-usual-step]').dataset.usualStep - 1];
    messages.value = usual[messages.name];
    minutes.value = usual[minutes.name];
    written(minutes);
  } else {
    messages.value = 0;
  }
  written(messages);
}

function followWait(part) {
  const { kind } = part.dataset;
  const toggle = form.elements[`${kind}-activity-on`];
  const isOn = form.elements[`${kind}-messages`].value !== '0';
  if (toggle.checked === isOn) return;
  toggle.checked = isOn;
  // Not heard by this script, only by the one that shows the part.
  toggle.dispatchEvent(new Event('change'));
}

// The five kinds share one mode, simple or advanced.
const modes = [...form.querySelectorAll('[data-shared-mode] input')];
function shareMode(value, from) {
  for (const radio of modes) {
    if (radio.value !== value || radio.checked || radio.name === from) continue;
    radio.checked = true;
    radio.dispatchEvent(new Event('change'));
  }
}
if (modes.some((radio) => radio.checked && radio.value === 'advanced')) shareMode('advanced');

function showFigures() {
  for (const figure of form.querySelectorAll('[data-reads]')) {
    const values = figure.dataset.reads.split(' ').map((pair) => pair.split(':')).map(([hole, name]) => [hole, form.elements[name].value]);
    figure.textContent = fill(figure.dataset.text, Object.fromEntries(values));
  }
  for (const part of KINDS.map(partOf)) {
    const settings = settingsOf(part.dataset.kind);
    const perDay = part.querySelector('[data-per-day]');
    const count = (24 * 60) / Math.max(Number(perDay.dataset.least), settings.intervalMinutes);
    perDay.textContent = fill(perDay.dataset.text, { count: count >= 10 ? String(Math.round(count)) : count.toFixed(1) });

    const wait = part.querySelector('[data-wait-said]');
    const { minMessages, windowMinutes } = settings.activity;
    wait.textContent = isWaiting(settings) ? fill(wait.dataset.text, { messages: minMessages ?? '', minutes: windowMinutes ?? '' }) : wait.dataset.off;
    wait.classList.toggle('badge--success', isWaiting(settings));

    part.querySelector('[data-blocked-by="NO_CHANNEL"]').hidden = Boolean(settings.channelId || sharedSettings().dropChannelId);
    part.querySelector('[data-blocked-by="NO_MODE"]').hidden = enabledModes(settings).length > 0;
  }
}

function showRules() {
  const shared = sharedSettings();
  const rules = shared.dropClaimRules;
  const fold = document.getElementById('drop-claim-rules');
  const isMissing = Boolean(rules.requiredRoleId) && rules.requiredRoleId === fold.dataset.missingRole;
  fold.querySelector('[data-rules-active]').hidden = !(rules.dailyLimit >= 1 || rules.minMemberDays >= 1 || rules.requiredRoleId);
  for (const part of fold.querySelectorAll('[data-role-missing]')) part.hidden = !isMissing;
  form.querySelector('[data-never-mentioned]').hidden = !shared.dropMentionJackpotOnly || shared.dropJackpotEnabled;
}

// What the page opened with: a tab that holds something else says so.
const opened = { global: JSON.stringify(sharedSettings()), ...Object.fromEntries(KINDS.map((kind) => [kind, JSON.stringify(settingsOf(kind))])) };
const isEdited = (id) => JSON.stringify(id === 'global' ? sharedSettings() : settingsOf(id)) !== opened[id];

function showTabs() {
  for (const id of ['global', ...KINDS]) {
    const notes = [id !== 'global' && stateOf(id) === 'blocked' && said.blocked, isEdited(id) && said.edited].filter(Boolean);
    const tab = tabOf(id);
    const badge = tab.querySelector('.tabs__count') ?? tab.appendChild(Object.assign(document.createElement('span'), { className: 'tabs__count' }));
    badge.textContent = notes.join(' · ');
    badge.hidden = !notes.length;
  }
}

function draw() {
  for (const part of KINDS.map(partOf)) showModes(part);
  showFigures();
  showRules();
  showTabs();
}

for (const type of ['input', 'change']) {
  form.addEventListener(type, ({ target }) => {
    const part = target.closest('[data-kind]');
    if (part && target.name === `${part.dataset.kind}-activity-on`) setWait(part, target.checked);
    else if (part && target.name === `${part.dataset.kind}-messages`) followWait(part);
    if (type === 'change' && target.closest('[data-shared-mode]')) shareMode(target.value, target.name);
    changed();
  });
}
// The shared settings are sent only when they were edited: another member may
// have changed them since the page was opened.
form.addEventListener('kotbo:write', (event) => {
  if (!isEdited('global')) event.detail.bodies.length = 0;
});

// The page opens again once saved: on the tab it was left on.
new MutationObserver(() => {
  try { sessionStorage.setItem(TAB, shownTab()); } catch { /* The first tab opens next time. */ }
  changed();
}).observe(root.querySelector('[role="tablist"]'), { attributes: true, subtree: true, attributeFilter: ['aria-selected'] });
try {
  const last = sessionStorage.getItem(TAB);
  if (last && last !== 'global') tabOf(last)?.click();
} catch { /* The first tab stays shown. */ }

// A block folded away stays so in this browser.
for (const fold of document.querySelectorAll('[data-fold]')) {
  const key = `kotbo_drops_${fold.dataset.fold}_collapsed`;
  try { fold.open = localStorage.getItem(key) !== '1'; } catch { /* Shown open. */ }
  fold.addEventListener('toggle', () => {
    try { localStorage.setItem(key, fold.open ? '0' : '1'); } catch { /* Kept for this visit only. */ }
  });
}

follow(draw);
