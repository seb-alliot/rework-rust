// The perks calculator of Boosts: the level that unlocks every perk ticked,
// and the boosts still missing for it.
const BOOSTS_PER_NITRO = 2;

const dressed = new WeakSet();

function dress(calculator) {
  if (dressed.has(calculator)) return;
  dressed.add(calculator);
  const boosts = Number(calculator.dataset.boosts);
  const result = calculator.querySelector('[data-boost-result]');
  const boxes = [...calculator.querySelectorAll('input[type="checkbox"]')];

  const count = () => {
    const wanted = boxes.filter((box) => box.checked);
    for (const box of boxes) box.closest('label').classList.toggle('boosts__chip--on', box.checked);
    result.classList.toggle('boosts__result--none', wanted.length === 0);
    if (wanted.length === 0) {
      result.textContent = calculator.dataset.none;
      return;
    }
    const top = wanted.reduce((highest, box) => (Number(box.dataset.tier) > Number(highest.dataset.tier) ? box : highest));
    const missing = Math.max(0, Number(top.dataset.needs) - Math.max(0, boosts));
    const text = missing === 0 ? calculator.dataset.reached : calculator.dataset.missing;
    result.textContent = text
      .replace('{tier}', top.dataset.tier)
      .replace('{boosts}', missing.toLocaleString(document.documentElement.lang || undefined))
      .replace('{people}', Math.ceil(missing / BOOSTS_PER_NITRO).toLocaleString(document.documentElement.lang || undefined));
  };

  calculator.addEventListener('change', count);
  count();
}

const dressAll = (within) => within.querySelectorAll('[data-boost-calculator]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
