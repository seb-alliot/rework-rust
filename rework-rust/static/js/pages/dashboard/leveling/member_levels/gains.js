// What earns XP: `components/member_levels/gains.html`. Says what the settings give
// as they change, and keeps the members and the multipliers picked.
const form = document.getElementById('gains');
const number = new Intl.NumberFormat(document.documentElement.lang);
const held = (name) => Number(form.elements[name].value);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

const SHOWS = {
  message: () => `${held('xpMin')} – ${held('xpMax')}`,
  cooldown: () => `${held('cooldownSeconds')} s`,
  voice: () => `${held('vocalXpPerMin')} / min`,
  hourly: () => `≈ ${number.format(Math.round((held('xpMin') + held('xpMax')) / 2 * (3600 / Math.max(1, held('cooldownSeconds')))))} XP`,
  voiceMinMembers: (text) => filled(text, { count: held('voiceMinMembers') }),
  dailyXpCap: (text) => (held('dailyXpCap') > 0 ? filled(text, { cap: number.format(held('dailyXpCap')) }) : ''),
  lengthBonusThreshold: (text) => filled(text, { count: held('lengthBonusThreshold') }),
  lengthBonusMaxMultiplier: (text) => filled(text, { max: held('lengthBonusMaxMultiplier') }),
  lengthExample(text) {
    const [threshold, most] = [held('lengthBonusThreshold'), held('lengthBonusMaxMultiplier')];
    return filled(text, {
      half: Math.round((threshold || 1) / 2), midMult: (1 + 0.5 * ((most || 1) - 1)).toFixed(2), threshold, maxMult: most.toFixed(2),
    });
  },
};

function show() {
  for (const place of form.querySelectorAll('[data-shows]')) {
    place.textContent = SHOWS[place.dataset.shows](place.dataset.text);
    place.hidden = !place.textContent;
  }
}
form.addEventListener('input', show);
show();

/** Tells the form its fields changed. */
const changed = () => form.dispatchEvent(new Event('input', { bubbles: true }));

const multipliers = form.querySelector('[data-multipliers]');
const adds = multipliers.querySelector('[data-adds-multiplier]');
// `search_select.js` renamed the select.
const role = multipliers.querySelector('.level-adder select');
const times = document.getElementById('multiplier-times');

function offer() {
  if (!adds) return;
  const taken = [...multipliers.querySelectorAll('tr[data-role]')].map((row) => row.dataset.role);
  for (const option of role.options) option.disabled = taken.includes(option.value);
  const isWrong = !times.value || !times.validity.valid;
  adds.disabled = !role.value || isWrong;
  adds.title = !role.value ? adds.dataset.needsRole : isWrong ? adds.dataset.needsTimes : '';
}
multipliers.addEventListener('input', offer);
multipliers.addEventListener('change', offer);
offer();

adds?.addEventListener('click', () => {
  const row = multipliers.querySelector('template').content.cloneNode(true).firstElementChild;
  const field = row.querySelector('input');
  row.dataset.role = role.value;
  row.cells[0].textContent = role.selectedOptions[0].text;
  row.querySelector('span').textContent = `${Number(times.value)}x`;
  field.name = `xpMultipliers.${role.value}`;
  field.value = Number(times.value);
  multipliers.querySelector('.level-none').before(row);
  role.value = '';
  times.value = 1.5;
  role.dispatchEvent(new Event('change', { bubbles: true }));
  changed();
});

multipliers.addEventListener('click', ({ target }) => {
  const drops = target.closest('[data-drops]');
  if (!drops) return;
  drops.closest('tr').remove();
  offer();
  changed();
});
