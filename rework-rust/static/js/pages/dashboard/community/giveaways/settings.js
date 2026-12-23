// `components/giveaways/settings.html`: the settings of the contests. Saving
// them applies them to the server and keeps them under a name; a saved one is
// put back in one click, what is in place being kept aside first.
import { asks } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { draw, unfold } from './announcement_preview.js';
import { api, bonusRoles, freeName, known, lookOf, roleName, said, settingsIn, whyNot } from './known.js';
import * as look from './look_fields.js';

const form = document.getElementById('giveaway-settings');
const fields = form.elements;
const refused = form.querySelector('[data-refused]');
const preview = form.querySelector('[data-announcement]');
const bonus = form.querySelector('[data-bonus]');
const bonusList = bonus.querySelector('ul');
const bonusRole = bonus.querySelector('select');
const addsBonus = bonus.querySelector('[data-adds-bonus]');
const saving = document.getElementById('giveaway-save');
const saveForm = document.getElementById('giveaway-save-form');
const saves = saving.querySelector('[type="submit"]');
/** The roles left out of the list to add from: those that already have more chances. */
const taken = new Map();

const { presets, templates } = known;
let isSending = false;

const number = (field) => (field.value === '' ? null : Number(field.value));
const picked = (select) => [...select.selectedOptions].map((option) => option.value);
const sameName = (one, other) => one.trim().toLowerCase() === other.trim().toLowerCase();
const freePresetName = () => freeName(known.settingsName, presets.map(({ name }) => name));
const twinOf = (presetId) => templates.find((template) => template.presetId === presetId);
/** A refusal of the page itself, said like one of the server. */
const refusal = (reason) => Object.assign(new Error(reason), { reason });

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
    bonusEntries: [...bonusList.children].map((line) => ({ ...known.config.bonusEntries.find((entry) => entry.roleId === line.dataset.role), roleId: line.dataset.role, weight: number(line.querySelector('input')) })),
    clanBonusEnabled: fields.clanBonusEnabled.checked,
    clanBonusWeight: number(fields.clanBonusWeight),
    showBonusRoles: fields.showBonusRoles.checked,
    defaultChannelId: fields.defaultChannelId.value || null,
  };
}

function follow() {
  const settings = written();
  form.querySelector('[data-clan-weight]').hidden = !settings.clanBonusEnabled;
  bonus.querySelector('[data-no-bonus]').hidden = bonusList.childElementCount > 0;
  addsBonus.disabled = !bonusRole.value;
  draw(preview, settings, { roles: bonusRoles(settings.bonusEntries), showsRoles: settings.showBonusRoles });
}

function say(place, error, otherwise) {
  place.textContent = whyNot(error, otherwise);
  place.hidden = false;
  place.scrollIntoView({ block: 'nearest' });
}

/** A role with more chances is no longer offered to add. */
function leaveOut(roleId) {
  const option = [...bonusRole.options].find(({ value }) => value === roleId);
  if (!option) return;
  taken.set(roleId, option);
  option.remove();
}

function addBonus() {
  const roleId = bonusRole.value;
  if (!roleId) return;
  const line = bonus.querySelector('template').content.firstElementChild.cloneNode(true);
  line.dataset.role = roleId;
  line.querySelector('span').textContent = `@${roleName(roleId)}`;
  bonusList.append(line);
  bonusRole.value = '';
  bonusRole.dispatchEvent(new Event('change', { bubbles: true }));
  leaveOut(roleId);
  follow();
}

function removeBonus(line) {
  const option = taken.get(line.dataset.role);
  if (option) bonusRole.append(option);
  taken.delete(line.dataset.role);
  line.remove();
  follow();
}

/**
 * The template that goes with saved settings. It keeps the look just written
 * and nothing else: prize, duration and winners stay to set. The one already
 * there is rewritten and not doubled.
 */
async function keepTemplateOf(preset, settings) {
  const { name } = preset;
  // A template of that name no saved settings point to yet is taken over:
  // saving would fail on a name already taken. The twin of other saved settings
  // stays theirs.
  const existing = twinOf(preset.id) ?? templates.find((template) => !template.presetId && sameName(template.name, name));
  const template = {
    name,
    presetId: preset.id,
    prize: existing?.prize || said.prizeToSet,
    description: existing?.description ?? null,
    winnerCount: existing?.winnerCount ?? 1,
    durationMinutes: existing?.durationMinutes ?? 1_440,
    channelId: existing?.channelId ?? settings.defaultChannelId ?? null,
    rpgXp: existing?.rpgXp ?? 0,
    rpgCoins: existing?.rpgCoins ?? 0,
    rpgItemId: existing?.rpgItemId ?? null,
    needValidation: existing?.needValidation ?? false,
    ignoreBonuses: existing?.ignoreBonuses ?? false,
    styleOverrides: lookOf(settings),
  };
  const answer = existing
    ? await send('PUT', `${api}/templates/${encodeURIComponent(existing.id)}`, template)
    : await send('POST', `${api}/templates`, template);
  if (!answer?.template) throw refusal(said.templateFailed);
}

async function save() {
  const over = saveForm.elements.over?.value || null;
  const name = saveForm.elements.name.value.trim() || freePresetName();
  // The name is checked before anything is written: refused afterwards, it
  // would leave the settings applied without the saved ones promised.
  if (presets.some((preset) => preset.id !== over && sameName(preset.name, name))) throw refusal(said.nameTaken);
  const applied = await send('PUT', `${api}/config`, written());
  if (!applied?.config) throw refusal(said.settingsFailed);
  // What the server really wrote is kept, not what the form held: a text
  // brought back to the usual one isn't a choice of the server.
  const kept = over
    ? await send('PUT', `${api}/config/presets/${encodeURIComponent(over)}`, { name, settings: applied.config })
    : await send('POST', `${api}/config/presets`, { name, settings: applied.config });
  if (!kept?.preset) throw refusal(said.settingsFailed);
  if (saveForm.elements.withTemplate.checked) await keepTemplateOf(kept.preset, settingsIn(applied));
}

/** These saved settings would bring back what the page shows. */
function bringsBack(preset, keys, settings) {
  if (!keys.every((key) => key in preset.settings)) return false;
  return Object.entries(preset.settings).every(([key, value]) => JSON.stringify(settings[key] ?? null) === JSON.stringify(value ?? null));
}

/**
 * Puts saved settings back. Only theirs leave: the bot writes the keys it gets.
 * What is in place leaves under a name first, unless saved settings already
 * say it.
 */
async function apply(preset) {
  const settings = written();
  const overwritten = Object.keys(preset.settings);
  const backup = presets.some((one) => bringsBack(one, overwritten, settings)) ? '' : freePresetName();
  const asked = [said.applies.replace('{name}', preset.name), said.appliesWhat + (backup ? ` ${said.appliesBackup.replace('{name}', backup)}` : '')];
  if (!await asks(asked.join('\n'), { confirmLabel: said.appliesLabel, tone: 'warning' })) return;
  await writing(async () => {
    if (backup) {
      // What the page shows, and not what the server holds: a change typed
      // without saving is also about to be lost.
      const kept = await send('POST', `${api}/config/presets`, { name: backup, settings });
      if (!kept?.preset) throw refusal(said.settingsFailed);
    }
    const applied = await send('PUT', `${api}/config`, { ...preset.settings });
    if (!applied?.config) throw refusal(said.settingsFailed);
  }, said.settingsFailed);
}

/** The template of renamed saved settings follows, unless another has that name. */
async function renameTwin(presetId, name) {
  const twin = twinOf(presetId);
  if (!twin || templates.some((template) => template.id !== twin.id && sameName(template.name, name))) return;
  const { id, guildId, ...kept } = twin;
  await send('PUT', `${api}/templates/${encodeURIComponent(id)}`, { ...kept, name }).catch(() => null);
}

async function rename(row, preset) {
  const name = row.querySelector('[data-new-name]').value.trim();
  if (!name) return;
  if (name === preset.name) return showRename(row, false);
  await writing(async () => {
    const renamed = await send('PUT', `${api}/config/presets/${encodeURIComponent(preset.id)}`, { name });
    if (!renamed?.preset) throw refusal(said.settingsFailed);
    await renameTwin(preset.id, name);
  }, said.settingsFailed);
}

async function remove(preset) {
  if (!await asks(`${said.deletesSaved}\n${said.deletesSavedWhat}`, { tone: 'danger' })) return;
  await writing(() => send('DELETE', `${api}/config/presets/${encodeURIComponent(preset.id)}`), said.savedNotDeleted);
}

/** A write after which the page comes back from the server. */
async function writing(write, otherwise) {
  if (isSending) return;
  isSending = true;
  refused.hidden = true;
  try {
    await write();
    location.reload();
  } catch (error) {
    isSending = false;
    say(refused, error, otherwise);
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

form.addEventListener('submit', (event) => event.preventDefault());
form.addEventListener('input', follow);
form.addEventListener('change', follow);
form.addEventListener('kotbo:filled', follow);

form.addEventListener('keydown', (event) => {
  const row = event.target.closest?.('[data-preset]');
  if (!row || !event.target.matches('[data-new-name]')) return;
  if (event.key === 'Enter') {
    event.preventDefault();
    rename(row, presets.find(({ id }) => id === row.dataset.preset));
  } else if (event.key === 'Escape') showRename(row, false);
});

form.addEventListener('click', ({ target }) => {
  const line = target.closest('[data-removes-bonus]')?.closest('li');
  const row = target.closest('[data-preset]');
  const preset = row && presets.find(({ id }) => id === row.dataset.preset);
  if (target.closest('[data-adds-bonus]')) addBonus();
  else if (line) removeBonus(line);
  else if (target.closest('[data-opens="giveaway-save"]')) openSave();
  else if (!preset) return;
  else if (target.closest('[data-unfolds]')) showSaved(target.closest('[data-unfolds]'), preset);
  else if (target.closest('[data-applies]')) apply(preset);
  else if (target.closest('[data-renames]')) showRename(row, true);
  else if (target.closest('[data-drops-name]')) showRename(row, false);
  else if (target.closest('[data-keeps-name]')) rename(row, preset);
  else if (target.closest('[data-deletes]')) remove(preset);
});

function openSave() {
  const { over, name, withTemplate } = saveForm.elements;
  if (over) over.value = '';
  name.value = freePresetName();
  name.placeholder = name.value;
  withTemplate.checked = true;
  saveForm.querySelector('[data-refused]').hidden = true;
}

saveForm.elements.over?.addEventListener('change', ({ target }) => {
  saveForm.elements.name.value = presets.find(({ id }) => id === target.value)?.name ?? freePresetName();
});

saveForm.addEventListener('submit', async (event) => {
  event.preventDefault();
  if (isSending) return;
  isSending = true;
  const usual = saves.textContent;
  Object.assign(saves, { disabled: true, textContent: saves.dataset.saving });
  saveForm.querySelector('[data-refused]').hidden = true;
  try {
    await save();
    location.reload();
  } catch (error) {
    isSending = false;
    Object.assign(saves, { disabled: false, textContent: usual });
    say(saveForm.querySelector('[data-refused]'), error, said.settingsFailed);
  }
});

for (const line of bonusList.children) leaveOut(line.dataset.role);
look.fill(form, known.config, known.ofTheBot);
follow();
