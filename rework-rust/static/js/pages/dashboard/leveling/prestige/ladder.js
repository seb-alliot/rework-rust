// The ladder of the prestige, drawn as it is set, and what an absence costs:
// `components/prestige/ladder.html`. Counted as `ladder_curve.rs` and the bot do.
import { send } from 'kotbo/send';

/** The form on the page, and what it was drawn with. */
let form;
let saved;
let savedCurve;
let families;
let gains;
let text;
const LIMITS = { ladderTierCount: [2, 30], ladderBaseRp: [10, 5_000], ladderExponent: [1, 2.5], ladderDivisions: [1, 5] };
const USUAL = { ladderTierCount: 19, ladderBaseRp: 250, ladderExponent: 1.35, ladderDivisions: 3 };
const ROMAN = ['', 'I', 'II', 'III', 'IV', 'V'];
/** XP of a message, as the levels give it unless they were changed. */
const XP_BY_MESSAGE = 20;
const REACTIONS = 10;
/** A month: what the decay is drawn over. */
const DAYS = 30;
const MOST_DECAY_DAYS = 365;
const PATIENCE = 300;

const language = document.documentElement.lang;
const number = (value) => value.toLocaleString(language);
const filled = (name, values = {}) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const find = (name) => form.querySelector(`[data-${name}]`);
const made = (tag, className = '', content = '') => Object.assign(document.createElement(tag), { className, textContent: content });
const held = (name) => Number(form.elements[name].value);

/** Within what the bot accepts: it does the same when it saves. */
function edited() {
  return Object.fromEntries(Object.entries(LIMITS).map(([name, [least, most]]) => {
    const written = form.elements[name].value;
    const value = written !== '' && Number.isFinite(Number(written)) ? Math.min(most, Math.max(least, Number(written))) : USUAL[name];
    return [name, name === 'ladderExponent' ? value : Math.round(value)];
  }));
}

function familyAt(at) {
  if (families[at]) return families[at];
  return { tier: `PRESTIGE_${at + 1}`, label: `Prestige ${at + 1}`, color: families[at % families.length].color };
}

function rounded(value) {
  const step = value >= 10_000 ? 250 : value >= 1_000 ? 50 : 10;
  return Math.round(value / step) * step;
}

/** The tiers a curve gives: the last one stands alone above the divisions. */
function ladderOf({ ladderTierCount: count, ladderBaseRp: base, ladderExponent: exponent, ladderDivisions: divisions }) {
  const hasApex = divisions > 1 && count >= 2;
  const graded = hasApex ? count - 1 : count;
  const tiers = [];
  let previous = -1;
  for (let at = 0; at < count; at++) {
    const isApex = hasApex && at === graded;
    const family = familyAt(isApex ? Math.ceil(graded / divisions) : Math.floor(at / divisions));
    const division = isApex ? 0 : at % divisions + 1;
    const isDivided = division > 0 && divisions > 1;
    const minRp = Math.max(at === 0 ? 0 : rounded(base * at ** exponent), previous + 1);
    previous = minRp;
    tiers.push({
      key: isDivided ? `${family.tier}_${division}` : family.tier,
      name: isDivided ? `${family.label} ${ROMAN[division] ?? division}` : family.label,
      minRp,
      color: family.color,
    });
  }
  return tiers;
}

/** What each tier asks for above the one before. */
const gapsOf = (ladder) => ladder.map((tier, at) => (at === 0 ? 0 : tier.minRp - ladder[at - 1].minRp));

// The first, the last, and one in five between them.
function axis(place, columns, first = 1) {
  const step = columns <= 10 ? 2 : 5;
  place.replaceChildren(...Array.from({ length: columns }, (_, at) => {
    const column = at + 1;
    return made('span', '', column === 1 || column === columns || column % step === 0 ? String(at + first) : '');
  }));
}

function bar(percent, title, color) {
  const [column, height] = [made('span'), made('i')];
  column.title = title;
  height.style.height = `${percent}%`;
  if (color) height.style.background = color;
  column.append(height);
  return column;
}

function drawLadder(ladder, isEdited) {
  const now = gapsOf(ladder);
  // Cut to the tiers drawn: a longer one would scale the bars on a column not shown.
  const before = isEdited ? gapsOf(saved).slice(0, now.length) : [];
  const highest = Math.max(...now, ...before, 1);
  find('ladder-bars').replaceChildren(...ladder.map((tier, at) => {
    const old = before[at];
    const title = `${tier.name} · ${number(tier.minRp)} RP`;
    const column = bar(Math.max(2, now[at] / highest * 100), old === undefined ? title : `${title} · ${text.prg_ladder_legend_saved} ${number(old)} RP`, `${tier.color}99`);
    if (old !== undefined) {
      const mark = made('b');
      mark.style.bottom = `calc(${Math.min(100, old / highest * 100)}% - 1px)`;
      column.append(mark);
    }
    return column;
  }));
  axis(find('ladder-axis'), ladder.length);
  find('legend').hidden = !before.length;
}

function duration(days) {
  if (!Number.isFinite(days)) return '-';
  if (days < 1) return text.prg_estimate_under_a_day;
  if (days < 60) return filled('prg_estimate_days', { days: Math.round(days) });
  if (days < 730) return filled('prg_estimate_months', { months: Math.round(days / 30) });
  return filled('prg_estimate_years', { years: (days / 365).toFixed(1) });
}

/** The first promotion, two tiers on the way, and the top. */
function drawMilestones(ladder) {
  const { rpPerXp, reactionRp, reactionDailyCap, dailyRpCap } = gains;
  const earned = held('activity') * XP_BY_MESSAGE * rpPerXp + Math.min(reactionDailyCap, REACTIONS) * reactionRp;
  const byDay = dailyRpCap > 0 ? Math.min(earned, dailyRpCap) : earned;
  const count = ladder.length;
  const places = [...new Set([1, Math.floor(count / 3), Math.floor(count * 2 / 3), count - 1])].filter((at) => at > 0 && at < count);
  find('milestones').replaceChildren(...places.map((at) => {
    const { name, minRp, color } = ladder[at];
    const [tile, title] = [made('div', 'level-tile'), made('small', '', name)];
    title.style.color = color;
    tile.append(title, made('b', '', `${number(minRp)} RP`), made('small', '', duration(byDay > 0 ? minRp / byDay : Infinity)));
    return tile;
  }));
}

function drawMembers(stats, ladder, isEdited) {
  // A server where nobody is ranked has nothing to show.
  const isKnown = stats?.total > 0;
  const said = find('impact-said');
  find('population').hidden = !isKnown;
  said.hidden = !isKnown || !isEdited;
  if (!isKnown) return;
  said.textContent = filled('prg_ladder_impact', { changed: number(stats.changed), total: number(stats.total) });
  const highest = Math.max(...stats.distribution, 1);
  find('population-bars').replaceChildren(...stats.distribution.map((count, at) =>
    bar(count > 0 ? Math.max(4, count / highest * 100) : 0, `${ladder[at]?.name ?? ''} · ${number(count)}`)));
  axis(find('population-axis'), stats.distribution.length);
}

/** What `days` without a message leave of `points`, as the bot takes them. */
function decayed(points, days, { isOn, grace, lost, share, floor }) {
  const billed = Math.min(MOST_DECAY_DAYS, days - grace);
  if (!isOn || billed <= 0 || points <= floor || (lost === 0 && share === 0)) return points;
  let left = points;
  for (let day = 0; day < billed; day++) {
    const loss = lost + Math.floor(left * share);
    if (loss <= 0) break;
    left = Math.max(floor, left - loss);
    if (left <= floor) break;
  }
  return left;
}

const listOf = (ladder) => ladder.map(({ key, name }) => `${key} ${name}`).join('\n');
let offered;

/** The floors are tiers of the ladder that will be saved. */
function offerFloors(ladder) {
  const tiers = listOf(ladder);
  if (tiers === offered) return;
  offered = tiers;
  const select = form.elements.decayFloorTierKey;
  const picked = select.value;
  const options = [select.options[0], ...ladder.map(({ key, name }) => new Option(name, key))];
  // A floor the new ladder doesn't have stays what the bot has, unseen.
  if (picked && !ladder.some(({ key }) => key === picked)) options.push(Object.assign(new Option('', picked), { hidden: true }));
  select.replaceChildren(...options);
  select.value = picked;
}

function drawDecay(preview, applied) {
  const floorKey = form.elements.decayFloorTierKey.value;
  const decay = {
    isOn: form.elements.decayEnabled.checked,
    grace: Math.max(0, Math.floor(held('decayGraceDays') || 0)),
    lost: Math.max(0, Math.floor(held('decayRpPerDay') || 0)),
    share: Math.min(1, Math.max(0, (held('decayPercentPerDay') || 0) / 100)),
    floor: applied.find(({ key }) => key === floorKey)?.minRp ?? 0,
  };
  // The member in the middle of the ladder: the mean is 0 while nobody played.
  const points = preview[Math.floor(preview.length / 2)]?.minRp || 1_000;
  const left = Array.from({ length: DAYS + 1 }, (_, days) => decayed(points, days, decay));
  const theirs = applied.findLast(({ minRp }) => points >= minRp)?.minRp ?? applied[0]?.minRp ?? 0;
  const lostOn = decay.isOn ? left.findIndex((rp) => rp < theirs) : -1;
  find('decay-said').textContent = lostOn === -1 ? text.prg_decay_preview_safe : filled('prg_decay_preview_demotion', { days: lostOn });
  find('decay-bars').replaceChildren(...left.map((rp, days) =>
    bar(Math.max(2, rp / Math.max(1, points) * 100), filled('prg_decay_preview_bar', { days, rp: number(rp) }))));
  axis(find('decay-axis'), left.length, 0);
  find('decay-desc').textContent = filled('prg_decay_preview_desc', { rp: number(points) });
  find('shows="decayGrace"').textContent = filled('prg_streak_days', { days: held('decayGraceDays') });
  find('shows="decayLost"').textContent = filled('prg_decay_lost_value', { rp: held('decayRpPerDay') });
  find('shows="decayShare"').textContent = filled('prg_decay_share_value', { percent: Math.round(held('decayPercentPerDay')) });
}

let timer;
let asked;
let turn = 0;
let members = null;

function ask(curve, redraw) {
  const body = { curve: { tierCount: curve.ladderTierCount, baseRp: curve.ladderBaseRp, exponent: curve.ladderExponent, divisions: curve.ladderDivisions } };
  const key = JSON.stringify(body);
  if (key === asked) return;
  asked = key;
  clearTimeout(timer);
  const now = ++turn;
  timer = setTimeout(async () => {
    const stats = await send('POST', form.dataset.impact, body).catch(() => null);
    if (now !== turn) return;
    members = Array.isArray(stats?.distribution) ? stats : null;
    redraw();
  }, PATIENCE);
}

function draw() {
  const curve = edited();
  const isEdited = Object.keys(LIMITS).some((name) => curve[name] !== savedCurve[name]);
  const preview = ladderOf(curve);
  const applied = isEdited ? preview : saved;
  find('tier-count').value = filled('prg_ladder_count_value', { count: curve.ladderTierCount });
  drawLadder(preview, isEdited);
  drawMilestones(preview);
  drawMembers(members, preview, isEdited);
  find('ladder-warning').hidden = !isEdited;
  find('warning-said').textContent = filled('prg_ladder_warning', { apex: number(preview.at(-1)?.minRp ?? 0) });
  offerFloors(applied);
  drawDecay(preview, applied);
  ask(curve, draw);
}

function start() {
  const drawn = document.getElementById('prestige-ladder');
  if (!drawn || drawn === form) return;
  form = drawn;
  ({ ladder: saved, curve: savedCurve, families, text, ...gains } = JSON.parse(form.dataset.drawn));
  offered = listOf(saved);
  asked = undefined;
  members = null;
  form.addEventListener('input', draw);
  form.addEventListener('change', draw);
  draw();
}
start();
document.addEventListener('kotbo:added', start);

// What was done with the roles or the decay may have moved the members.
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id !== 'tier-roles' || !form.isConnected) return;
  asked = undefined;
  ask(edited(), draw);
});

document.addEventListener('click', ({ target }) => {
  const resets = target.closest('[data-resets]');
  if (!resets || !form?.isConnected) return;
  for (const [name, value] of Object.entries(JSON.parse(resets.dataset.resets))) form.elements[name].value = value;
  form.elements.ladderTierCount.dispatchEvent(new Event('input', { bubbles: true }));
});
