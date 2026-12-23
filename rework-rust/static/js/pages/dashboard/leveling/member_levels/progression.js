// The curve of the levels, drawn as it is set: `components/member_levels/progression.html`.
// It is counted as `level_curve.rs` and the bot do.
import { notices } from 'kotbo/notices';

const form = document.getElementById('progression');
const { saved, earns, roles, text } = JSON.parse(form.dataset.drawn);
const LIMITS = { baseXp: [1, 10_000], linearXp: [0, 10_000], exponent: [1, 4], maxLevel: [0, 1_000] };
const USUAL = { baseXp: 100, linearXp: 200, exponent: 2, maxLevel: 0 };
const FIELDS = { baseXp: 'curveBaseXp', linearXp: 'curveLinearXp', exponent: 'curveExponent', maxLevel: 'maxLevel' };
const MOST_DRAWN = 30;
const PATIENCE = 300;

const language = document.documentElement.lang;
const number = (value) => value.toLocaleString(language);
const filled = (name, values = {}) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const find = (name) => form.querySelector(`[data-${name}]`);
const made = (tag, className = '', content = '') => Object.assign(document.createElement(tag), { className, textContent: content });

/** Within what the bot accepts: it does the same when it saves. */
function normal(curve) {
  return Object.fromEntries(Object.entries(LIMITS).map(([name, [least, most]]) => {
    const value = Number.isFinite(curve[name]) ? Math.min(most, Math.max(least, curve[name])) : USUAL[name];
    return [name, name === 'exponent' ? value : Math.round(value)];
  }));
}

const edited = () => normal(Object.fromEntries(Object.entries(FIELDS).map(([name, field]) => [name, form.elements[field].valueAsNumber])));

function xpFor(level, curve) {
  if (level < 0) return 0;
  const capped = curve.maxLevel > 0 ? Math.min(level, curve.maxLevel) : level;
  return Math.round(curve.baseXp * capped ** curve.exponent + curve.linearXp * capped);
}

/** What each level asks for, from the first. */
function costs(curve) {
  const count = curve.maxLevel > 0 ? Math.min(MOST_DRAWN, curve.maxLevel) : MOST_DRAWN;
  return Array.from({ length: count }, (_, at) => xpFor(at + 1, curve) - xpFor(at, curve));
}

// The first, the last, and one in five between them.
function axis(place, columns) {
  const step = columns <= 10 ? 2 : 5;
  place.replaceChildren(...Array.from({ length: columns }, (_, at) => {
    const level = at + 1;
    return made('span', '', level === 1 || level === columns || level % step === 0 ? String(level) : '');
  }));
}

function bar(percent, title) {
  const column = made('span');
  const height = made('i');
  column.title = title;
  height.style.height = `${percent}%`;
  column.append(height);
  return column;
}

function drawCurve(curve, isEdited) {
  const now = costs(curve);
  const before = isEdited ? costs(saved).slice(0, now.length) : [];
  const highest = Math.max(...now, ...before, 1);
  find('curve-bars').replaceChildren(...now.map((xp, at) => {
    const old = before[at];
    const title = `${filled('lv_curve_milestone', { level: at + 1 })} : ${number(xp)} XP`;
    const column = bar(Math.max(2, xp / highest * 100), old === undefined ? title : `${title} · ${text.lv_curve_legend_saved} ${number(old)} XP`);
    if (old !== undefined) {
      const mark = made('b');
      mark.style.bottom = `calc(${Math.min(100, old / highest * 100)}% - 1px)`;
      column.append(mark);
    }
    return column;
  }));
  axis(find('curve-axis'), now.length);
  find('legend').hidden = !before.length;
}

function duration(days) {
  if (!Number.isFinite(days)) return '-';
  if (days < 1) return text.lv_estimate_under_a_day;
  if (days < 60) return filled('lv_estimate_days', { days: Math.round(days) });
  if (days < 730) return filled('lv_estimate_months', { months: Math.round(days / 30) });
  return filled('lv_estimate_years', { years: (days / 365).toLocaleString(language, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) });
}

function drawMilestones(curve) {
  const messages = Number(form.elements.activity.value);
  const earned = earns.byMessage * Math.min(messages, earns.mostMessages);
  const byDay = earns.dailyCap > 0 ? Math.min(earned, earns.dailyCap) : earned;
  // Past the ceiling, they would all ask for the same.
  const levels = [5, 10, 25, 50].filter((level) => !curve.maxLevel || level < curve.maxLevel);
  if (curve.maxLevel) levels.push(curve.maxLevel);
  find('milestones').replaceChildren(...levels.map((level) => {
    // Reached when the level before is left.
    const xp = xpFor(level - 1, curve);
    const tile = made('div', 'level-tile');
    tile.append(
      made('small', '', filled('lv_curve_milestone', { level })),
      made('b', '', filled('lv_curve_milestone_total', { xp: number(xp) })),
      made('small', '', duration(byDay > 0 ? xp / byDay : Infinity)),
    );
    return tile;
  }));
}

function impactOf({ changed, lowered, total: members }) {
  const total = number(members);
  if (!changed) return text.lv_curve_impact_none;
  if (changed === 1) return filled(lowered === 1 ? 'lv_curve_impact_one_lowered' : 'lv_curve_impact_one', { total });
  return filled(lowered > 0 ? 'lv_curve_impact_many_lowered' : 'lv_curve_impact_many', { changed: number(changed), total, lowered: number(lowered) });
}

function drawMembers(stats, isEdited) {
  // A server without members has nothing to show.
  const isKnown = stats?.total > 0;
  const [said, moves, beyond] = [find('impact-said'), find('role-moves'), find('beyond')];
  find('population').hidden = !isKnown;
  said.hidden = !isKnown || !isEdited;
  const moved = isKnown && isEdited ? stats.rewardMoves ?? [] : [];
  moves.hidden = !moved.length;
  if (!isKnown) return;
  said.textContent = impactOf(stats);
  moves.querySelector('ul').replaceChildren(...moved.map(({ roleId, gained, lost }) => {
    const row = made('li');
    row.append(made('span', '', roles[roleId] ?? filled('lv_unknown_role', { id: roleId })));
    if (gained > 0) row.append(made('b', 'is-good', `+${number(gained)}`));
    if (lost > 0) row.append(made('b', 'is-bad', `−${number(lost)}`));
    return row;
  }));
  const highest = Math.max(...stats.distribution, 1);
  find('population-bars').replaceChildren(...stats.distribution.map((count, at) =>
    bar(count > 0 ? Math.max(4, count / highest * 100) : 0, filled('lv_curve_population_bar', { level: at + 1, count: number(count) }))));
  axis(find('population-axis'), stats.distribution.length);
  beyond.hidden = !(stats.beyond > 0);
  beyond.textContent = filled('lv_curve_population_beyond', { count: number(stats.beyond), level: stats.distribution.length });
}

/** The rewards above the ceiling, which nobody gets. */
function markRewards({ maxLevel }) {
  for (const row of document.querySelectorAll('[data-rewards] tr[data-level]')) {
    const mark = row.querySelector('.level-unreachable');
    mark.hidden = !(maxLevel > 0 && Number(row.dataset.level) > maxLevel);
    mark.title = filled('lv_reward_unreachable_hint', { level: maxLevel });
  }
}

let timer;
let asked;
let turn = 0;

function ask(curve, isEdited) {
  const query = new URLSearchParams(curve).toString();
  if (query === asked) return;
  asked = query;
  clearTimeout(timer);
  const now = ++turn;
  timer = setTimeout(async () => {
    const stats = await fetch(`${form.dataset.impact}?${query}`).then((response) => (response.ok ? response.json() : null)).catch(() => null);
    if (now === turn) drawMembers(Array.isArray(stats?.distribution) ? stats : null, isEdited);
  }, PATIENCE);
}

function draw() {
  const curve = edited();
  const isEdited = Object.keys(FIELDS).some((name) => curve[name] !== saved[name]);
  drawCurve(curve, isEdited);
  drawMilestones(curve);
  markRewards(curve);
  ask(curve, isEdited);
}
form.addEventListener('input', draw);
document.addEventListener('kotbo:reward', draw);
draw();

form.addEventListener('click', ({ target }) => {
  const resets = target.closest('[data-resets]');
  if (!resets) return;
  for (const [name, value] of Object.entries(JSON.parse(resets.dataset.resets))) form.elements[name].value = value;
  form.elements.maxLevel.dispatchEvent(new Event('input', { bubbles: true }));
});

// How many levels the new curve moved, or that it couldn't.
form.addEventListener('kotbo:written', ({ target, detail }) => {
  if (target !== form) return;
  const { resynced } = detail.answer ?? {};
  if (resynced === null) notices.error(text.lv_toast_resync_failed);
  else if (resynced > 0) notices.success(resynced === 1 ? text.lv_toast_resynced_one : filled('lv_toast_resynced', { count: number(resynced) }));
});
