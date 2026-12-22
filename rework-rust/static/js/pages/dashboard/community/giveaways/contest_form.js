// `components/giveaways/contest_form.html`: the window a contest is launched
// from, and the same fields kept under a name as a template. Its mode only
// decides the first field and what the last button does. Also unfolds the
// announcement of a template in the list.
import { send } from 'kotbo/send';
import { draw, unfold } from './announcement_preview.js';
import * as conditions from './conditions.js';
import { api, awaitsPrize, bonusRoles, freeName, itemName, known, lookFrom, lookOf, lookOfTheBot, said, whyNot } from './known.js';
import * as look from './look_fields.js';

const MINUTE = 60_000;
const MINUTES = { minutes: 1, hours: 60, days: 1440 };
/** What the bot takes: a minute at least, a year at most. */
const LONGEST = 525_600;

const dialog = document.getElementById('giveaway-window');
const form = document.getElementById('giveaway-form');
const fields = form.elements;
const submits = dialog.querySelector('[type="submit"]');
const refused = form.querySelector('[data-refused]');
const preview = form.querySelector('[data-announcement]');
const extras = form.querySelector('.giveaway-extras');
const ownLook = form.querySelector('[data-look]');
const endModes = [...form.querySelectorAll('[data-end-mode]')];
const lookSources = [...form.querySelectorAll('[data-look-from]')];
const quick = [...form.querySelectorAll('[data-quick]')];

/** `launch` publishes the contest, `template` keeps the fields under a name. */
let mode = 'launch';
/** The template the window rewrites, empty when it makes one. */
let editing = '';
/** `duration` counts from the launch, `date` aims at an instant. */
let endMode = 'duration';
/** `plain`, `server` or `custom`. */
let lookSource = 'plain';
let isSending = false;

const EMPTY = {
  name: '', prize: '', description: '', winnerCount: 1, durationValue: 1, durationUnit: 'hours', endMode: 'duration', endsAt: '',
  channelId: null, ignoreBonuses: false, needValidation: false, conditions: [], createDiscordEvent: false, lookSource: 'plain',
  useRewards: false, rpgXp: 0, rpgCoins: 0, rpgItemId: null,
};

const press = (buttons, wanted) => buttons.forEach((button) => button.setAttribute('aria-pressed', String(button === wanted)));
const twoDigits = (number) => String(number).padStart(2, '0');
/** An instant as a date-and-time field holds it, where the browser is. */
const inField = (date) => `${date.getFullYear()}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())}T${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())}`;
const templateOf = (id) => known.templates.find((template) => template.id === id) ?? null;

function pick(select, value) {
  select.value = value ?? '';
  select.dispatchEvent(new Event('change', { bubbles: true }));
}

/** Minutes back in the unit they read best in. */
function split(minutes) {
  if (minutes % 1440 === 0) return { durationValue: minutes / 1440, durationUnit: 'days' };
  if (minutes % 60 === 0) return { durationValue: minutes / 60, durationUnit: 'hours' };
  return { durationValue: minutes, durationUnit: 'minutes' };
}

const writtenMinutes = () => (Number(fields.durationValue.value) || 1) * MINUTES[fields.durationUnit.value];

/** How long the contest lasts, however it is written. */
function minutesLong() {
  if (endMode !== 'date') return writtenMinutes();
  const target = new Date(fields.endsAt.value).getTime();
  if (!Number.isFinite(target)) return 0;
  // Rounded up: a date field has no seconds, and "ends at 8 pm" must not close
  // at 7:59.
  return Math.ceil((target - Date.now()) / MINUTE);
}

const lastsRight = () => minutesLong() >= 1 && minutesLong() <= LONGEST;

/** The rewards of the game sent with the contest: none when the box is off. */
function rewards() {
  if (!fields.useRewards.checked) return { rpgXp: 0, rpgCoins: 0, rpgItemId: '' };
  return { rpgXp: Number(fields.rpgXp.value) || 0, rpgCoins: Number(fields.rpgCoins.value) || 0, rpgItemId: fields.rpgItemId.value.trim() };
}

/**
 * What the contest takes of the look. A plain announcement leaves with the
 * whole look of the bot and not with nothing: the bot lays the settings of the
 * server under what a contest keeps, and nothing kept would inherit them.
 */
function keptLook() {
  if (lookSource === 'server') return {};
  if (lookSource === 'custom') return look.read(ownLook);
  return lookOfTheBot();
}

function showEnd() {
  const isDate = endMode === 'date';
  press(endModes, endModes.find((button) => button.dataset.endMode === endMode));
  for (const part of form.querySelectorAll('[data-end]')) part.hidden = (part.dataset.end === 'date') !== isDate;
  const label = form.querySelector('[data-end-label]');
  label.textContent = isDate ? label.dataset.date : label.dataset.duration;
  fields.endsAt.required = isDate;
  fields.durationValue.required = !isDate;
}

function showLookSource() {
  const pressed = lookSources.find((button) => button.dataset.lookFrom === lookSource);
  press(lookSources, pressed);
  form.querySelector('[data-look-help]').textContent = pressed.dataset.help;
  ownLook.hidden = lookSource !== 'custom';
}

/** What changes with each key: the preview, and whether it can be sent. */
function follow() {
  const isRight = lastsRight();
  form.querySelector('[data-end-hint]').hidden = !isRight;
  form.querySelector('[data-end-invalid]').hidden = isRight;
  form.querySelector('[data-rewards]').hidden = !fields.useRewards.checked;
  press(quick, quick.find((button) => button.dataset.quick === fields.durationValue.value && button.dataset.unit === fields.durationUnit.value));
  submits.disabled = isSending || !isRight || (mode === 'launch' && !fields.channelId.value);
  const given = rewards();
  draw(preview, { ...known.config, ...keptLook() }, {
    contest: {
      prize: fields.prize.value,
      description: fields.description.value,
      // An emptied number field would announce "null winner".
      winnerCount: Number(fields.winnerCount.value) || 1,
      participants: 0,
      coins: given.rpgCoins,
      xp: given.rpgXp,
      item: itemName(given.rpgItemId),
      needValidation: fields.needValidation.checked,
      endsAt: new Date(Date.now() + minutesLong() * MINUTE),
    },
    roles: fields.ignoreBonuses.checked ? [] : bonusRoles(known.config.bonusEntries),
    showsRoles: known.config.showBonusRoles,
  });
}

/** The fields a saved template holds. */
function fromTemplate(template) {
  return {
    name: template.name,
    // The prize a template waits with isn't one: copied, it would have to be
    // erased before writing.
    prize: awaitsPrize(template) ? '' : template.prize,
    description: template.description ?? '',
    winnerCount: template.winnerCount,
    ...split(template.durationMinutes),
    endMode: 'duration',
    endsAt: '',
    channelId: template.channelId ?? null,
    ignoreBonuses: template.ignoreBonuses ?? false,
    needValidation: template.needValidation ?? false,
    // A template without conditions of its own follows the rules of the server.
    conditions: template.conditions ?? conditions.ofTheServer(known.config),
    createDiscordEvent: template.createDiscordEvent ?? false,
    lookSource: lookFrom(template),
    useRewards: (template.rpgXp ?? 0) > 0 || (template.rpgCoins ?? 0) > 0 || Boolean(template.rpgItemId),
    rpgXp: template.rpgXp ?? 0,
    rpgCoins: template.rpgCoins ?? 0,
    rpgItemId: template.rpgItemId ?? null,
  };
}

const blank = () => ({ ...EMPTY, conditions: conditions.ofTheServer(known.config) });

/** Writes `values` in the fields, and `template`'s own look in those of the look. */
function write(values, template) {
  for (const name of ['name', 'prize', 'description', 'winnerCount', 'durationValue', 'durationUnit', 'endsAt', 'rpgXp', 'rpgCoins']) fields[name].value = values[name];
  for (const name of ['ignoreBonuses', 'needValidation', 'createDiscordEvent', 'useRewards']) fields[name].checked = values[name];
  pick(fields.channelId, values.channelId);
  pick(fields.rpgItemId, values.rpgItemId);
  conditions.write(values.conditions);
  endMode = values.endMode;
  lookSource = values.lookSource;
  look.fill(ownLook, lookOf({ ...lookOfTheBot(), ...(template?.styleOverrides ?? {}) }), known.config);
  // The second-rank options open by themselves when the contest has one.
  extras.open = values.needValidation || values.ignoreBonuses || values.createDiscordEvent || values.useRewards || values.lookSource !== 'plain';
  showEnd();
  showLookSource();
  follow();
}

function open(as, template) {
  mode = as;
  editing = (as === 'template' && template?.id) || '';
  for (const part of form.querySelectorAll('[data-only]')) part.hidden = part.dataset.only !== mode;
  dialog.querySelector('.modal__title').textContent = form.dataset[`${mode}Title`];
  dialog.querySelector('.modal__description').textContent = form.dataset[`${mode}Subtitle`];
  const { launch, saves, updates } = submits.dataset;
  submits.textContent = mode === 'launch' ? launch : (editing ? updates : saves);
  fields.name.required = mode === 'template';
  if (fields.template) fields.template.value = '';
  refused.hidden = true;
  isSending = false;
  dialog.showModal();
}

/** A blank launch, but for the channel the server proposes. */
function openLaunch() {
  open('launch');
  write({ ...blank(), channelId: known.config.defaultChannelId });
}

/** The same form, to keep settings under a name. */
function openTemplate(template) {
  open('template', template);
  const held = template ? fromTemplate(template) : blank();
  write({
    ...held,
    // Kept here, where the line is corrected as it is saved: the prize is
    // required, and erasing it would forbid saving anything else.
    prize: template?.prize ?? '',
    name: template ? held.name : freeName(known.templateName, known.templates.map(({ name }) => name)),
    channelId: held.channelId ?? known.config.defaultChannelId,
  }, template);
}

/**
 * Copies a template in the launch, or empties it back on "no template". The
 * name stays aside: it names the template, not the contest. A template with no
 * channel leaves the one already picked.
 */
function startFrom(template) {
  const held = template ? fromTemplate(template) : blank();
  write({ ...held, name: fields.name.value, channelId: held.channelId || fields.channelId.value || null }, template);
}

function setEndMode(wanted) {
  if (endMode === wanted) return;
  // The deadline already picked stays: another way to write it isn't another contest.
  if (wanted === 'date') fields.endsAt.value = inField(new Date(Date.now() + writtenMinutes() * MINUTE));
  else {
    const { durationValue, durationUnit } = split(Math.max(1, minutesLong()));
    fields.durationValue.value = durationValue;
    fields.durationUnit.value = durationUnit;
  }
  endMode = wanted;
  showEnd();
  follow();
}

function setLookSource(wanted) {
  if (lookSource === wanted) return;
  // The own fields open on what the preview showed, not on a blank page.
  if (wanted === 'custom') look.fill(ownLook, lookOf({ ...known.config, ...keptLook() }), known.config);
  lookSource = wanted;
  showLookSource();
  follow();
}

async function launch() {
  const channelId = fields.channelId.value;
  if (!fields.prize.value.trim() || !Number(fields.winnerCount.value) || !lastsRight() || !channelId) return;
  await send('POST', api, {
    prize: fields.prize.value.trim(),
    // Always sent, even empty: the bot would otherwise fall back on an
    // inherited one, which couldn't be removed.
    description: fields.description.value,
    winnerCount: Number(fields.winnerCount.value),
    durationMinutes: minutesLong(),
    channelId,
    ignoreBonuses: fields.ignoreBonuses.checked,
    ...rewards(),
    needValidation: fields.needValidation.checked,
    conditions: conditions.read(),
    createDiscordEvent: fields.createDiscordEvent.checked,
    styleOverrides: keptLook(),
  });
}

async function keep() {
  if (!fields.prize.value.trim()) return;
  const given = rewards();
  const template = {
    name: fields.name.value.trim() || freeName(known.templateName, known.templates.map(({ name }) => name)),
    prize: fields.prize.value.trim(),
    description: fields.description.value.trim() || null,
    winnerCount: Number(fields.winnerCount.value),
    durationMinutes: minutesLong(),
    channelId: fields.channelId.value || null,
    ...given,
    // A template keeps "no item" as null, where the launch reads an empty text.
    rpgItemId: given.rpgItemId || null,
    needValidation: fields.needValidation.checked,
    ignoreBonuses: fields.ignoreBonuses.checked,
    conditions: conditions.read(),
    createDiscordEvent: fields.createDiscordEvent.checked,
    styleOverrides: keptLook(),
  };
  if (editing) await send('PUT', `${api}/templates/${encodeURIComponent(editing)}`, template);
  else await send('POST', `${api}/templates`, template);
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  if (isSending || submits.disabled) return;
  isSending = true;
  submits.disabled = true;
  refused.hidden = true;
  try {
    await (mode === 'template' ? keep() : launch());
    // What the page shows comes from the server.
    location.reload();
  } catch (error) {
    isSending = false;
    refused.textContent = whyNot(error, mode === 'template' ? said.templateFailed : said.launchFailed);
    refused.hidden = false;
    refused.scrollIntoView({ block: 'nearest' });
    follow();
  }
});

form.addEventListener('input', follow);
form.addEventListener('change', ({ target }) => {
  if (target === fields.template) startFrom(templateOf(target.value));
  else follow();
});

form.addEventListener('click', ({ target }) => {
  const end = target.closest('[data-end-mode]');
  const source = target.closest('[data-look-from]');
  const duration = target.closest('[data-quick]');
  if (end) setEndMode(end.dataset.endMode);
  else if (source) setLookSource(source.dataset.lookFrom);
  else if (duration) {
    fields.durationValue.value = duration.dataset.quick;
    fields.durationUnit.value = duration.dataset.unit;
    follow();
  } else if (target.closest('[data-plain-look]')) {
    look.fill(ownLook, lookOf(lookOfTheBot()), known.config);
    follow();
  } else if (target.closest('[data-removes-condition], [data-adds-condition]')) follow();
});
form.addEventListener('kotbo:filled', follow);

document.addEventListener('click', ({ target }) => {
  const edits = target.closest('[data-edits-template]');
  const unfolds = target.closest('[data-template] [data-unfolds]');
  if (target.closest('[data-launches]')) openLaunch();
  else if (target.closest('[data-new-template]')) openTemplate(null);
  else if (edits) openTemplate(templateOf(edits.dataset.editsTemplate));
  else if (unfolds) showTemplate(unfolds);
});

/** What a template would publish now: the look of the server under its own. */
function showTemplate(button) {
  const holder = unfold(button);
  const template = templateOf(button.closest('[data-template]').dataset.template);
  if (!holder || !template) return;
  draw(holder, { ...known.config, ...template.styleOverrides }, {
    contest: {
      prize: template.prize,
      description: template.description ?? '',
      winnerCount: template.winnerCount,
      // No one joined yet: a template isn't a contest.
      participants: 0,
      coins: template.rpgCoins ?? 0,
      xp: template.rpgXp ?? 0,
      item: itemName(template.rpgItemId),
      needValidation: template.needValidation ?? false,
      endsAt: new Date(Date.now() + template.durationMinutes * MINUTE),
    },
    roles: template.ignoreBonuses ? [] : bonusRoles(known.config.bonusEntries),
    showsRoles: known.config.showBonusRoles,
  });
}
