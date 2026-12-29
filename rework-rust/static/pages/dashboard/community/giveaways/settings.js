// `components/giveaways/settings.html`: the settings of the contests. htmx sends
// them, to be saved under a name, or kept aside before saved ones are put back.
import { draw, unfold } from './announcement_preview.js';
import { bonusRoles, freeName, known, said, startsAnew } from './known.js';
import * as look from './look_fields.js';

let form;
let fields;
let preview;
let bonus;
let bonusList;
let bonusRole;
let addsBonus;
/** The roles left out of the list to add from: those that already have more chances. */
const taken = new Map();

const number = (field) => (field.value === '' ? null : Number(field.value));
const picked = (select) => [...select.selectedOptions].map((option) => option.value);
const freePresetName = () => freeName(known.settingsName, known.presets.map(({ name }) => name));

/** The settings as the form holds them, over those the page was opened with. */
function written() {
  const texts = Object.fromEntries([...form.querySelectorAll('[data-text] textarea, [data-look] input[name], [name="joinButtonLabel"], [name="joinButtonEmoji"], [name="joinButtonStyle"]')].map((field) => [field.name, field.value]));
  // A colour field writes its own way: one left as it was keeps how the server wrote it.
  for (const [key, value] of Object.entries(texts)) {
    const saved = known.config[key];
    if (/^#[\da-f]{6}$/i.test(value) && typeof saved === 'string' && saved.toLowerCase() === value.toLowerCase()) texts[key] = saved;
  }
  // A picture never set stays unset, and not an empty address.
  for (const key of ['thumbnailUrl', 'imageUrl']) if (texts[key] === '' && known.config[key] === null) texts[key] = null;
  return {
    ...known.config,
    ...texts,
    managerRoleIds: picked(fields.managerRoleIds),
    requiredRoleIds: picked(fields.requiredRoleIds),
    blockedRoleIds: picked(fields.blockedRoleIds),
    minAccountAgeDays: number(fields.minAccountAgeDays),
    minMemberAgeDays: number(fields.minMemberAgeDays),
    minLevel: number(fields.minLevel),
    blockLinkedAccounts: fields.blockLinkedAccounts.checked,
    // An entry the server gave keeps what else it holds.
    bonusEntries: [...bonusList.children].map((line) => ({ ...known.config.bonusEntries.find((entry) => entry.roleId === line.dataset.role), roleId: line.dataset.role, weight: number(line.querySelector('input[type="number"]')) })),
    clanBonusEnabled: fields.clanBonusEnabled.checked,
    clanBonusWeight: number(fields.clanBonusWeight),
    showBonusRoles: fields.showBonusRoles.checked,
    showParticipantCount: fields.showParticipantCount.checked,
    showParticipantsButton: fields.showParticipantsButton.checked,
    defaultChannelId: fields.defaultChannelId.value || null,
  };
}

function follow() {
  const settings = written();
  form.querySelector('[data-clan-weight]').hidden = !settings.clanBonusEnabled;
  bonus.querySelector('[data-no-bonus]').hidden = bonusList.childElementCount > 0;
  addsBonus.disabled = !bonusRole.value;
  prepareApplies(settings);
  draw(preview, settings, { roles: bonusRoles(settings.bonusEntries), showsRoles: settings.showBonusRoles });
}

/** A role with more chances is no longer offered to add. */
function leaveOut(roleId) {
  const option = [...bonusRole.options].find(({ value }) => value === roleId);
  if (!option) return;
  taken.set(roleId, option);
  option.remove();
}

/** The lines the server just added leave the list to add from. */
function followBonus() {
  for (const line of bonusList.children) {
    if (line.dataset.role === bonusRole.value) {
      bonusRole.value = '';
      bonusRole.dispatchEvent(new Event('change', { bubbles: true }));
    }
    leaveOut(line.dataset.role);
  }
}

function removeBonus(line) {
  const option = taken.get(line.dataset.role);
  if (option) bonusRole.append(option);
  taken.delete(line.dataset.role);
  line.remove();
  follow();
}

/** These saved settings would bring back what the page shows. */
function bringsBack(preset, keys, settings) {
  if (!keys.every((key) => key in preset.settings)) return false;
  return Object.entries(preset.settings).every(([key, value]) => JSON.stringify(settings[key] ?? null) === JSON.stringify(value ?? null));
}

/**
 * What each button that puts saved settings back asks and sends. What is in place
 * leaves under a name first, unless saved settings already say it.
 */
function prepareApplies(settings) {
  const [backup, asked] = [freePresetName(), said.applies];
  for (const button of form.querySelectorAll('[data-applies]')) {
    const preset = known.presets.find(({ id }) => id === button.closest('[data-preset]').dataset.preset);
    if (!preset) continue;
    const overwritten = Object.keys(preset.settings);
    button.value = known.presets.some((one) => bringsBack(one, overwritten, settings)) ? '' : backup;
    const what = said.appliesWhat + (button.value ? ` ${said.appliesBackup.replace('{name}', backup)}` : '');
    button.dataset.confirms = `${asked.replace('{name}', preset.name)}\n${what}`;
  }
}

function showRename(row, isRenaming) {
  row.querySelector('[data-shown-name]').hidden = isRenaming;
  row.querySelector('[data-usual-actions]').hidden = isRenaming;
  row.querySelector('[data-rename-actions]').hidden = !isRenaming;
  const field = row.querySelector('[data-new-name]');
  field.hidden = !isRenaming;
  if (isRenaming) field.select();
}

/** The announcement these saved settings would bring back: those in place fill what they don't hold. */
function showSaved(button, preset) {
  const holder = unfold(button);
  if (!holder) return;
  const settings = written();
  draw(holder, { ...settings, ...preset.settings }, {
    roles: bonusRoles(preset.settings.bonusEntries ?? settings.bonusEntries),
    showsRoles: preset.settings.showBonusRoles ?? settings.showBonusRoles,
  });
}

/** Works with the settings the server just drew. */
function connect() {
  const drawn = document.getElementById('giveaway-settings');
  if (!drawn || drawn === form) return;
  form = drawn;
  fields = form.elements;
  preview = form.querySelector('[data-announcement]');
  bonus = form.querySelector('[data-bonus]');
  bonusList = bonus.querySelector('ul');
  bonusRole = bonus.querySelector('select');
  addsBonus = bonus.querySelector('[data-adds-bonus]');
  taken.clear();

  form.addEventListener('submit', (event) => event.preventDefault());
  form.addEventListener('input', follow);
  form.addEventListener('change', follow);
  form.addEventListener('kotbo:filled', follow);
  form.addEventListener('keydown', (event) => {
    const row = event.target.closest?.('[data-preset]');
    if (!row || !event.target.matches('[data-new-name]')) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      row.querySelector('[data-keeps-name]').click();
    } else if (event.key === 'Escape') showRename(row, false);
  });
  form.addEventListener('click', ({ target }) => {
    const line = target.closest('[data-removes-bonus]')?.closest('li');
    const row = target.closest('[data-preset]');
    if (line) removeBonus(line);
    else if (target.closest('[data-opens="giveaway-save"]')) openSave();
    else if (!row) return;
    else if (target.closest('[data-unfolds]')) showSaved(target.closest('[data-unfolds]'), known.presets.find(({ id }) => id === row.dataset.preset));
    else if (target.closest('[data-renames]')) showRename(row, true);
    else if (target.closest('[data-drops-name]')) showRename(row, false);
  });
  // The name it already has isn't sent, nor an empty one.
  form.addEventListener('htmx:confirm', (event) => {
    if (!event.target.matches('[data-keeps-name]')) return;
    const row = event.target.closest('[data-preset]');
    const [name, had] = [row.querySelector('[data-new-name]').value.trim(), row.querySelector('.giveaway-row__name').textContent];
    if (name && name !== had) return;
    event.preventDefault();
    if (name) showRename(row, false);
  });

  followBonus();
  look.fill(form, known.config, known.ofTheBot);
  follow();
}

/** The window that asks for a name, drawn again with the saved settings. */
function connectSave() {
  const saveForm = document.getElementById('giveaway-save-form');
  if (!saveForm || saveForm.dataset.isConnected) return;
  saveForm.dataset.isConnected = 'true';
  const saves = document.getElementById('giveaway-save').querySelector('[type="submit"]');
  const usual = saves.textContent;
  saveForm.elements.over?.addEventListener('change', ({ target }) => {
    saveForm.elements.name.value = known.presets.find(({ id }) => id === target.value)?.name ?? freePresetName();
  });
  saveForm.addEventListener('htmx:beforeRequest', () => {
    Object.assign(saves, { disabled: true, textContent: saves.dataset.saving });
  });
  saveForm.addEventListener('htmx:afterRequest', ({ detail }) => {
    if (!detail.successful) Object.assign(saves, { disabled: false, textContent: usual });
  });
}

function openSave() {
  const saveForm = document.getElementById('giveaway-save-form');
  const { over, name, withTemplate } = saveForm.elements;
  if (over) over.value = '';
  name.value = freePresetName();
  name.placeholder = name.value;
  withTemplate.checked = true;
  startsAnew(saveForm, said.settingsFailed);
}

connect();
connectSave();
document.addEventListener('kotbo:replaced', () => {
  const before = form;
  connect();
  connectSave();
  // The saved ones alone may have changed, or a role been added.
  if (form !== before || !form?.isConnected) return;
  followBonus();
  follow();
});
