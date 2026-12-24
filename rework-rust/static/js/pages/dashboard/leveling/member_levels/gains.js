// What earns XP: `components/member_levels/gains.html`. Says what the settings give
// as they change.
const number = new Intl.NumberFormat(document.documentElement.lang);
const held = (name) => Number(document.getElementById('gains').elements[name].value);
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
  for (const place of document.querySelectorAll('#gains [data-shows]')) {
    place.textContent = SHOWS[place.dataset.shows](place.dataset.text);
    place.hidden = !place.textContent;
  }
}
document.addEventListener('input', ({ target }) => target.form?.id === 'gains' && show());
document.addEventListener('kotbo:added', ({ target }) => {
  // One more multiplier, or one less: an edit of the form around them.
  if (target.id === 'xp-multipliers') target.dispatchEvent(new Event('change', { bubbles: true }));
  // The tab drawn again.
  show();
});
show();
