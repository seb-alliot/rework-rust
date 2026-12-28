// What earns prestige points: `components/prestige/gains.html`. Says what the
// settings give as they change, and draws what a streak adds, day after day.
let form;
let text;
const DAYS = 30;
/** Messages a day of a member who writes regularly, and the XP of one. */
const MESSAGES = 30;
const XP_BY_MESSAGE = 20;
const REACTIONS = 10;

const language = document.documentElement.lang;
const held = (name) => Number(form.elements[name].value) || 0;
const filled = (name, values) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const find = (name) => form.querySelector(`[data-${name}]`);
const made = (tag, content = '') => Object.assign(document.createElement(tag), { textContent: content });

function byDay() {
  const earned = MESSAGES * XP_BY_MESSAGE * held('rpPerXp') + Math.min(held('reactionDailyCap'), REACTIONS) * held('reactionRp');
  return held('dailyRpCap') > 0 ? Math.min(earned, held('dailyRpCap')) : earned;
}

const SHOWS = {
  byXp: () => `×${held('rpPerXp')}`,
  byReaction: () => `${held('reactionRp')} RP`,
  reactions: () => String(held('reactionDailyCap')),
  byDay: () => `≈ ${Math.round(byDay()).toLocaleString(language)} RP`,
  streakBonus: () => filled('prg_streak_bonus_value', { percent: Math.round(held('streakBonusPerDay')) }),
  streakMost: () => `+${filled('percent', { n: Math.round(held('streakMaxBonus')) })}`,
  streakGrace: () => filled('prg_streak_days', { days: held('streakGraceDays') }),
  streakFreezes: () => String(held('streakMaxFreezes')),
};

/** What a streak of `days` multiplies the points by, as the bot counts it. */
function multiplier(days) {
  if (days <= 1 || !form.elements.streakEnabled.checked) return 1;
  const [bonus, most] = [Math.max(0, held('streakBonusPerDay')) / 100, Math.max(0, held('streakMaxBonus')) / 100];
  return 1 + Math.min(most, bonus * (days - 1));
}

// The first, the last, and one in five between them.
function axis(place, columns) {
  place.replaceChildren(...Array.from({ length: columns }, (_, at) => {
    const day = at + 1;
    return made('span', day === 1 || day === columns || day % 5 === 0 ? String(day) : '');
  }));
}

function drawStreak() {
  const curve = Array.from({ length: DAYS }, (_, at) => multiplier(at + 1));
  const highest = Math.max(...curve, 1.01);
  find('streak-peak').textContent = filled('prg_streak_preview_peak', { percent: Math.round((highest - 1) * 100) });
  find('streak-bars').replaceChildren(...curve.map((times, at) => {
    const [column, height] = [made('span'), made('i')];
    column.title = filled('prg_streak_preview_bar', { day: at + 1, percent: Math.round((times - 1) * 100) });
    height.style.height = `${Math.max(2, (times - 1) / Math.max(0.01, highest - 1) * 100)}%`;
    column.append(height);
    return column;
  }));
  axis(find('streak-axis'), DAYS);
}

function show() {
  for (const place of form.querySelectorAll('[data-shows]')) place.textContent = SHOWS[place.dataset.shows]();
  drawStreak();
}

function start() {
  const drawn = document.getElementById('prestige-gains');
  if (!drawn || drawn === form) return;
  form = drawn;
  text = JSON.parse(form.dataset.drawn);
  form.addEventListener('input', show);
  show();
}
start();
document.addEventListener('kotbo:added', start);
