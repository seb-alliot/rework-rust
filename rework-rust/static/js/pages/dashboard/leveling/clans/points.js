// The points of the clans: `components/clans/points.html`. Draws what a level
// gives once the scale follows its cost, and gives or takes points by hand.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const gains = document.getElementById('clan-gains');
const text = JSON.parse(gains.dataset.drawn);
const language = document.documentElement.lang;
const filled = (name, values) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const made = (tag, content = '') => Object.assign(document.createElement(tag), { textContent: content });

// The rules below are those of the bot (`@kotbo/shared`, `leveling/curve.ts` and
// `leveling/clanPoints.ts`): the scale shown is the one it applies.
const LOWEST_REFERENCE = 2;
const MOST_BY_LEVEL = 1_000_000;
const MOST_BY_HAND = 1_000_000;
const SHOWN_LEVELS = [2, 10, 50, 100];
const USUAL_CURVE = { baseXp: 100, linearXp: 200, exponent: 2, maxLevel: 0 };
const CURVE_BOUNDS = { baseXp: [1, 10_000], linearXp: [0, 10_000], exponent: [1, 4], maxLevel: [0, 1_000] };

function bounded(value, usual, [least, most]) {
  // A missing value is the usual one, not zero.
  const number = value === null || value === undefined ? NaN : Number(value);
  return Number.isFinite(number) ? Math.min(most, Math.max(least, number)) : usual;
}

function curveOf(raw) {
  const curve = {};
  for (const [name, bounds] of Object.entries(CURVE_BOUNDS)) {
    const value = bounded(raw?.[name], USUAL_CURVE[name], bounds);
    curve[name] = name === 'exponent' ? value : Math.round(value);
  }
  return curve;
}
const curve = curveOf(JSON.parse(gains.dataset.curve));

function xpForLevel(level) {
  if (!Number.isFinite(level) || level < 0) return 0;
  const capped = curve.maxLevel > 0 ? Math.min(level, curve.maxLevel) : level;
  return Math.round(curve.baseXp * capped ** curve.exponent + curve.linearXp * capped);
}

/** The XP between the level before `level` and it. */
const crossedXp = (level) => xpForLevel(level - 1) - xpForLevel(level - 2);

/** What reaching `level` gives, `flat` being given as it is at `reference`. */
function pointsFor(level, flat, reference) {
  const base = Number.isFinite(flat) ? Math.floor(flat) : 0;
  if (base <= 0) return 0;
  const crossed = crossedXp(level);
  if (crossed <= 0) return 0;
  const atReference = crossedXp(reference);
  if (atReference <= 0) return Math.min(base, MOST_BY_LEVEL);
  const points = base * crossed / atReference;
  return Number.isFinite(points) ? Math.min(MOST_BY_LEVEL, Math.max(0, Math.round(points))) : MOST_BY_LEVEL;
}

function drawScale() {
  const flat = Number(gains.elements.clanXpPerLevelUp.value);
  const asked = Number(gains.elements.clanXpReferenceLevel.value);
  const reference = Math.max(LOWEST_REFERENCE, Math.floor(asked) || LOWEST_REFERENCE);
  gains.querySelector('[data-reference-said]').textContent = filled('clan_reference_level_hint', { level: asked, points: flat });
  const levels = [...new Set([...SHOWN_LEVELS, reference])]
    .filter((level) => level >= LOWEST_REFERENCE && (curve.maxLevel === 0 || level <= curve.maxLevel))
    .sort((one, other) => one - other);
  gains.querySelector('[data-scale]').replaceChildren(...levels.map((level) => {
    const row = made('tr');
    row.classList.toggle('is-reference', level === reference);
    row.append(
      made('td', filled('clan_preview_level_n', { level })),
      made('td', pointsFor(level, flat, reference).toLocaleString(language)),
    );
    return row;
  }));
}
gains.addEventListener('input', drawScale);
drawScale();

// Points given or taken by hand: a form `[data-gives]`, whose buttons `[data-way]`
// say which way. The amount is always written above zero.
const targetOf = (form) => form.elements.clanId?.value || form.elements.userId?.value || '';

function showWays(form) {
  const isSet = Boolean(targetOf(form));
  for (const button of form.querySelectorAll('[data-way]')) {
    button.disabled = !isSet;
    // `data-refused`: why it is off.
    button.title = isSet ? '' : button.dataset.refused ?? '';
  }
}

async function give(form, way) {
  const amount = Number(form.elements.amount.value);
  if (form.elements.amount.value === '' || !Number.isFinite(amount) || Math.round(amount) < 1) return notices.error(text.clan_err_invalid_amount);
  const { api, said, addFailed, removeFailed } = form.dataset;
  const ofMember = Boolean(form.elements.userId);
  const body = {
    clanId: ofMember ? null : targetOf(form),
    ...(ofMember && { userId: targetOf(form) }),
    amount: way * Math.max(1, Math.min(MOST_BY_HAND, Math.round(amount))),
  };
  const buttons = form.querySelectorAll('[data-way]');
  for (const button of buttons) button.disabled = true;
  try {
    const answer = await send('POST', api, body);
    // What repaid a debt didn't reach the ranking: it is said.
    const repaid = answer?.debtRepaid ?? 0;
    notices.success(ofMember && repaid > 0 ? filled('clan_points_debt_repaid', { amount: repaid.toLocaleString(language) }) : text[said]);
    location.reload();
  } catch (error) {
    notices.error((typeof error.reason === 'string' && error.reason) || text[way < 0 ? removeFailed : addFailed]);
    showWays(form);
  }
}

for (const form of document.querySelectorAll('[data-gives]')) {
  form.addEventListener('submit', (event) => event.preventDefault());
  for (const type of ['change', 'input']) form.addEventListener(type, () => showWays(form));
  form.addEventListener('click', ({ target }) => {
    const way = Number(target.closest('[data-way]')?.dataset.way);
    if (way && targetOf(form)) give(form, way);
  });
  showWays(form);
}
