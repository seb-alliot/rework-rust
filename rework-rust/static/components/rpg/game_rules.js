// `components/rpg/game_rules.html`: a notch writes several fields at once, and the
// fields alone say which notch they are on. The previews are worked out as the bot does
// (`rpgRuleScales.ts` and `rpgRules.ts`).
const LONGEST_STREAK = 3650;
const RARITIES = { COMMON: 'fishWeightCommon', UNCOMMON: 'fishWeightUncommon', RARE: 'fishWeightRare', EPIC: 'fishWeightEpic', LEGENDARY: 'fishWeightLegendary' };

const fieldsOf = (card) => [...card.querySelectorAll('.rpg-rule input')];
const said = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

const PREVIEWS = {
  fishing(preview, card) {
    const fields = Object.entries(RARITIES).map(([rarity, name]) => [rarity, card.querySelector(`[name="${name}"]`)]);
    let weights = fields.map(([, field]) => Number(field.value));
    // All at zero, nothing could be caught: the game keeps the usual ones.
    if (!(weights.reduce((sum, weight) => sum + weight, 0) > 0)) weights = fields.map(([, field]) => Number(field.dataset.usual));
    const total = weights.reduce((sum, weight) => sum + weight, 0);
    const names = JSON.parse(preview.dataset.names);
    return fields.map(([rarity], at) => said(preview.dataset.said, { rarity: names[rarity], pct: Math.round((weights[at] * 100) / total) })).join(' · ');
  },
  streak(preview, card) {
    const value = (name) => Number(card.querySelector(`[name="${name}"]`).value);
    const most = value('dailyStreakMaxBonusPct') / 100;
    const bonus = (day) => {
      const early = Math.min(day - 1, value('dailyStreakEarlyDays'));
      const whole = early * (value('dailyStreakEarlyStepPct') / 100) + (day - 1 - early) * (value('dailyStreakLateStepPct') / 100);
      return Math.min(most, Math.round(whole * 100) / 100);
    };
    const day7 = Math.round(bonus(7) * 100);
    for (let day = 2; day <= LONGEST_STREAK; day += 1) {
      if (bonus(day) >= most) return said(preview.dataset.said, { day7, capDay: day });
    }
    return said(preview.dataset.uncapped, { day7 });
  },
};

function show(card) {
  const fields = fieldsOf(card);
  const toggle = card.querySelector('header .toggle');
  const mode = card.querySelector('footer input[type="radio"]:checked')?.value ?? 'simple';
  card.dataset.mode = mode;
  const isClosed = Boolean(toggle && !toggle.checked);
  // Kept as they are, and sent all the same.
  card.querySelector('[data-rules]').inert = isClosed;
  for (const field of fields) {
    field.readOnly = isClosed || (mode === 'simple' && !field.closest('.rpg-rule--extra'));
  }

  const holds = (step) => Object.entries(step).every(([name, value]) => Number(card.querySelector(`[name="${name}"]`).value) === value);
  let isOff = false;
  for (const scale of card.querySelectorAll('[data-scale]')) {
    const buttons = [...scale.querySelectorAll('button')];
    const at = buttons.findIndex((button) => holds(JSON.parse(button.dataset.sets)));
    buttons.forEach((button, index) => button.setAttribute('aria-pressed', String(index === at)));
    scale.querySelector('output').value = at < 0 ? scale.dataset.other : buttons[at].textContent;
    isOff ||= at < 0;
  }
  card.querySelector('[data-off-notches]').hidden = !isOff;

  const isModified = isClosed || fields.some((field) => field.value !== field.dataset.usual);
  card.querySelector('[data-modified]').hidden = !isModified;
  card.querySelector('[data-resets]').hidden = !isModified || card.disabled;
  const preview = card.querySelector('[data-preview]');
  if (preview) preview.textContent = PREVIEWS[preview.dataset.preview](preview, card);
}

document.addEventListener('click', ({ target }) => {
  const card = target.closest('[data-rule-card]');
  const step = target.closest('[data-sets]');
  if (!card || (!step && !target.closest('[data-resets]'))) return;
  if (step) {
    for (const [name, value] of Object.entries(JSON.parse(step.dataset.sets))) card.querySelector(`[name="${name}"]`).value = value;
  } else {
    for (const field of fieldsOf(card)) field.value = field.dataset.usual;
    const toggle = card.querySelector('header .toggle');
    if (toggle) toggle.checked = true;
  }
  card.dispatchEvent(new Event('input', { bubbles: true }));
});
for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    const card = target.closest('[data-rule-card]');
    if (card) show(card);
  });
}

const showAll = (within) => within.querySelectorAll('[data-rule-card]').forEach(show);
showAll(document);
document.addEventListener('kotbo:added', ({ target }) => showAll(target));
