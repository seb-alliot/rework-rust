// What the members will see of a drop of the shown kind, and what a week of
// them gives, with the settings as they are in the form. The texts of the
// announcement are the bot's, in the language of the server.
import { markdownOf } from 'kotbo/markdown';
import { ITEMS, enabledModes, fill, follow, form, partOf, savedOf, settingsOf, sharedSettings, shownTab, state, whenDrawn } from './form_state.js';

let preview;
let said;
let labels;
let announcement;
let modePills;
let jackpot;
let modeNames;
/** The colours of the bot's embeds. */
const USUAL = '#5865f2';
const JACKPOT = '#fee75c';
const AMOUNT_MOST = 1_000_000;
const WEEK = 7 * 24 * 60;
const INTERVAL = { min: 5, max: 10_080, usual: 360 };
const RACE_WINNERS = { min: 2, max: 50, usual: 3 };
/** The mode picked among those that are on. */
let picked = null;

function within(value, { min, max, usual }) {
  const number = Number(value);
  return Number.isFinite(number) ? Math.min(max, Math.max(min, Math.trunc(number))) : usual;
}

/** The item most likely to fall: « 1 item » isn't what will. */
function likeliestItem(settings) {
  const [top] = [...settings.items].sort((a, b) => b.weight - a.weight);
  const chip = top && [...partOf(ITEMS).querySelectorAll('[data-picks]')].find((each) => each.dataset.picks === top.itemId);
  return chip ? `${chip.dataset.emoji} ${chip.dataset.name}` : null;
}

function showAnnouncement(kind, settings, shared) {
  const modes = enabledModes(settings);
  const mode = modes.includes(picked) ? picked : modes[0];
  announcement.hidden = !mode;
  if (!mode) return;

  modePills.hidden = modes.length < 2;
  modePills.replaceChildren(...modes.map((each) => {
    const pill = Object.assign(document.createElement('button'), { type: 'button', className: 'filters__link', textContent: modeNames[each] });
    pill.dataset.mode = each;
    if (each === mode) pill.setAttribute('aria-current', 'true');
    return pill;
  }));
  const mayBeJackpot = Boolean(shared.dropJackpotEnabled) && kind !== ITEMS;
  jackpot.hidden = !mayBeJackpot;
  const isJackpot = mayBeJackpot && jackpot.querySelector('input').checked;

  // An example in the middle of the range: the real amount is drawn each time.
  const middle = Math.round((settings[mode].minAmount + settings[mode].maxAmount) / 2);
  const amount = isJackpot ? Math.min(AMOUNT_MOST, middle * shared.dropJackpotMultiplier) : middle;
  const values = {
    amount: new Intl.NumberFormat(labels.locale === 'fr' ? 'fr-FR' : 'en-US').format(amount),
    resource: (kind === ITEMS && likeliestItem(settings)) || labels.resources[kind],
    winners: String(settings.race.winnerCount),
    // Discord writes it as a relative time, in the member's language.
    closes: new Intl.RelativeTimeFormat(labels.locale, { numeric: 'auto' }).format(settings.window.durationMinutes ?? 0, 'minute'),
  };
  const embed = announcement.querySelector('.discord-embed-preview');
  embed.style.setProperty('--embed-color', isJackpot ? JACKPOT : USUAL);
  embed.querySelector('.discord-embed-preview__title').textContent = isJackpot ? labels.jackpotTitle : labels.title;
  embed.querySelector('.discord-embed-preview__body').replaceChildren(markdownOf(fill(labels[mode], values)));
  embed.querySelector('[data-claims]').textContent = labels.claimButton;

  // As the bot does: a role mentioned for the jackpots only stays quiet otherwise.
  const role = form.elements.dropMentionRoleId.selectedOptions[0];
  const isMentioned = Boolean(shared.dropMentionRoleId) && (isJackpot || !shared.dropMentionJackpotOnly);
  const mention = announcement.querySelector('.discord-embed-preview__content');
  mention.hidden = !isMentioned;
  mention.replaceChildren(Object.assign(document.createElement('b'), { className: 'emoji-text__mention', textContent: role?.textContent.trim() ?? '' }));
}

/** A week of drops of this kind, each one supposed claimed. */
function weekOf(kind, settings, shared) {
  const modes = enabledModes(settings);
  if (!modes.length) return null;
  const drops = WEEK / within(settings.intervalMinutes, INTERVAL);
  const each = drops / modes.length;
  const boost = kind !== ITEMS && shared.dropJackpotEnabled ? 1 + (shared.dropJackpotMultiplier - 1) / shared.dropJackpotChance : 1;
  const mean = (mode) => ((settings[mode].minAmount + settings[mode].maxAmount) / 2) * boost;
  let given = 0;
  if (settings.first.enabled) given += each * mean('first');
  if (settings.race.enabled) given += each * mean('race') * within(settings.race.winnerCount, RACE_WINNERS);
  return { drops, given, open: settings.window.enabled ? { drops: each, toEach: mean('window') } : null };
}

const rounded = (value) => Math.round(value).toLocaleString(document.documentElement.lang);

function showWeek(kind, settings, shared) {
  const week = weekOf(kind, settings, shared);
  const estimate = preview.querySelector('[data-estimate]');
  estimate.hidden = !week;
  if (!week) return;
  const resource = savedOf(kind).label;
  const given = estimate.querySelector('[data-distributed]');
  given.hidden = !(week.given > 0);
  given.textContent = fill(said.distributed, { drops: rounded(week.drops), total: rounded(week.given), resource });
  // A field emptied while it is typed in gives no number: the line waits for one.
  const open = estimate.querySelector('[data-open-to-all]');
  open.hidden = !week.open || !Number.isFinite(week.open.toEach);
  if (!open.hidden) open.textContent = fill(said.window, { amount: rounded(week.open.toEach), resource, drops: rounded(week.open.drops) });
}

function draw() {
  const kind = shownTab();
  if (kind === 'global' || !labels) return;
  const [settings, shared] = [settingsOf(kind), sharedSettings()];
  showAnnouncement(kind, settings, shared);
  showWeek(kind, settings, shared);
}

whenDrawn(() => {
  preview = document.getElementById('drops-preview');
  said = JSON.parse(preview.dataset.said);
  labels = state.announcement;
  announcement = preview.querySelector('[data-announcement]');
  modePills = preview.querySelector('[data-shown-mode]');
  jackpot = preview.querySelector('[data-as-jackpot]');
  modeNames = { first: said.first, race: said.race, window: said.window_mode };
  preview.addEventListener('click', ({ target }) => {
    const pill = target.closest('[data-mode]');
    if (!pill) return;
    picked = pill.dataset.mode;
    draw();
  });
  jackpot.addEventListener('change', (event) => {
    // Not a setting of the form, which the preview may sit in.
    event.stopPropagation();
    draw();
  });
  follow(draw);
});
