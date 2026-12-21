// The tower besides its floors: the section opened last, the figures worked out from
// its settings, and the climbs played by the bot. The formulas are the bot's
// (`rpgTowerPolicy.ts`).
import { send } from 'kotbo/send';

const written = (value) => value.toLocaleString(document.documentElement.lang);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

// The next visit starts where this one ended.
const place = document.querySelector('[data-tower-place]').dataset.towerPlace;
const kept = `kotbo_tower_nav_${location.pathname.split('/')[2]}`;
try {
  const last = JSON.parse(localStorage.getItem(kept));
  if (!location.search && last?.view) location.replace(`?${new URLSearchParams(last)}`);
  else localStorage.setItem(kept, place);
} catch {
  // Nothing can be kept: it starts from the first section.
}

// The settings shown on demand, and what they hold while they aren't.
const more = [...document.querySelectorAll('details[data-more]')];
for (const part of more) {
  const recap = part.querySelector('[data-recap]');
  const show = () => {
    recap.textContent = [...part.querySelectorAll('.field')].map((field) => `${field.querySelector('label').textContent.trim()} : ${field.querySelector('input').value}`).join(' · ');
  };
  part.addEventListener('input', show);
  show();
}
const opener = document.querySelector('[data-opens-more]');
opener?.addEventListener('click', () => {
  const opens = opener.getAttribute('aria-pressed') !== 'true';
  for (const part of more) part.open = opens;
  opener.setAttribute('aria-pressed', String(opens));
  opener.textContent = opens ? opener.dataset.lessText : opener.dataset.opensMore;
});
// The browser can't lead to a refused field it doesn't show.
document.addEventListener('invalid', ({ target }) => target.closest('details')?.setAttribute('open', ''), { capture: true });

/** Calls `show` now, and once `dependent_fields.js` followed each change of `form`. */
function followed(form, show) {
  for (const type of ['input', 'change']) form.addEventListener(type, () => setTimeout(show));
  show();
}

const ATTACK = 20;
const FOE = { health: 70, attack: 13 };
const STEEP_FLOORS = 24;

const rules = document.querySelector('[data-tower-rules]');
if (rules) {
  const { entryMode, inheritCapPercent, floorGrowthPercent } = rules.elements;
  const lead = document.querySelector('[data-lead]');
  const attackOf = (strength) => {
    const inherited = entryMode.value === 'RESET' ? 0 : Math.min(inheritCapPercent.value / 100, 0.2 * Math.log10(1 + strength / ATTACK));
    return Math.round(ATTACK * (1 + inherited));
  };
  followed(rules, () => {
    for (const line of document.querySelectorAll('[data-strength]')) line.textContent = written(attackOf(Number(line.dataset.strength)));
    lead.textContent = filled(lead.dataset.lead, { ratio: (attackOf(20_000_000) / attackOf(20)).toFixed(2) });
    const rate = floorGrowthPercent.value / 100;
    for (const line of document.querySelectorAll('[data-foe]')) {
      const above = Number(line.dataset.floor) - 1;
      const steep = Math.min(above, STEEP_FLOORS);
      line.textContent = written(Math.round(FOE[line.dataset.foe] * (1 + rate) ** steep * (1 + rate / 2) ** (above - steep)));
    }
  });
}

const upgrade = document.querySelector('[data-tower-upgrade]');
if (upgrade) {
  const field = (name) => upgrade.querySelector(`[data-edited] [name="${name}"]`);
  const costs = upgrade.querySelector('[data-costs]');
  followed(upgrade, () => {
    const { unit, most, usualName } = field('effect').selectedOptions[0].dataset;
    field('perLevel').closest('.field').querySelector('label').textContent = unit;
    field('perLevel').max = most;
    field('name').placeholder = usualName;
    const levels = Math.max(1, field('maxLevel').valueAsNumber || 1);
    const costOf = (_, level) => written(Math.round(field('baseCost').value * (1 + field('costGrowthPercent').value / 100) ** level));
    const list = Array.from({ length: Math.min(levels, 6) }, costOf).join(' · ');
    costs.textContent = filled(costs.dataset.costs, { list: levels > 6 ? `${list} …` : list });
  });
}

const reward = document.querySelector('[data-tower-reward]');
if (reward?.elements.limitPeriod) {
  const { maxPurchases, limitPeriod } = reward.elements;
  // Without a most, there is nothing to count again.
  followed(reward, () => {
    limitPeriod.disabled = !(Number(maxPurchases.value) > 0);
  });
}

const merchant = document.querySelector('[data-tower-merchant]');
if (merchant) {
  const value = (name) => Number(merchant.elements[`merchant.${name}`].value);
  merchant.addEventListener('change', ({ target }) => {
    // They always sell something.
    if (target.name === 'merchant.offers' && !merchant.querySelector('[name="merchant.offers"]:checked')) target.checked = true;
  });
  followed(merchant, () => {
    for (const line of merchant.querySelectorAll('[data-price]')) {
      const { price, floor } = line.dataset;
      line.textContent = written(Math.max(1, Math.round(value(`${price}Price`) + floor * value(`${price}PricePerFloor`))));
    }
  });
}

const simulator = document.querySelector('[data-tower-simulator]');
simulator?.addEventListener('submit', async (event) => {
  event.preventDefault();
  const { className, runs, skills } = simulator.elements;
  const submit = simulator.querySelector('[type="submit"]');
  const label = submit.querySelector('span');
  const refusal = document.querySelector('[data-simulation-refused]');
  const usual = label.textContent;
  const heats = [...simulator.querySelectorAll('[name="heat"]:checked')];
  submit.disabled = true;
  label.textContent = submit.dataset.busyText;
  refusal.hidden = true;
  try {
    const asked = { className: className.value, runs: Number(runs.value), skills: skills.checked, heatMask: heats.reduce((mask, { value }) => mask | Number(value), 0) };
    showClimbs(await send(...simulator.dataset.sends.split(' '), asked));
  } catch ({ reason }) {
    refusal.hidden = false;
    refusal.querySelector('.callout__text').textContent = typeof reason === 'string' ? reason : refusal.dataset.simulationRefused;
  }
  submit.disabled = false;
  label.textContent = usual;
});

function showClimbs(climbs) {
  const results = document.querySelector('[data-simulation]');
  const { floorText } = results.dataset;
  const nameOf = (floor) => filled(floorText, { floor });
  for (const tile of results.querySelectorAll('[data-result]')) tile.querySelector('.metric-card__value').textContent = written(climbs[tile.dataset.result]);
  /** One line of the list `name` for each of `items`, its parts written by `parts`. */
  const list = (name, items, parts) => {
    const place = results.querySelector(`[data-list="${name}"]`);
    const model = place.querySelector('template');
    place.replaceChildren(model, ...items.map((item) => {
      const line = model.content.firstElementChild.cloneNode(true);
      const { width, ...texts } = parts(item);
      for (const [part, text] of Object.entries(texts)) line.querySelector(`[data-part="${part}"]`).textContent = text;
      if (width !== undefined) line.querySelector('[data-part="bar"] i').style.width = `${width}%`;
      return line;
    }));
    results.querySelector(`[data-none="${name}"]`)?.toggleAttribute('hidden', items.length > 0);
  };
  const worst = Math.max(1, ...climbs.deathsByFloor.map(({ deaths }) => deaths));
  list('floors', climbs.deathsByFloor, ({ floor, deaths }) => ({ name: nameOf(floor), deaths, width: (deaths / worst) * 100 }));
  list('killers', climbs.topKillers, ({ name, deaths }) => ({ name, deaths }));
  const cards = climbs.cards ?? [];
  list('cards', cards, ({ floor, variant, chance, name, arrivals, cleared, deaths }) => {
    const rate = arrivals > 0 ? Math.round((deaths / arrivals) * 100) : 0;
    const about = [variant && `(${chance} %)`, name && `· ${name}`].filter(Boolean).join(' ');
    return { floor: nameOf(variant ? `${floor}-${variant}` : floor), name: about, arrivals, cleared, deaths, rate: arrivals > 0 ? `${rate} %` : '–', width: rate };
  });
  results.querySelector('[data-simulated-cards]').hidden = !cards.length;
  const capped = results.querySelector('[data-capped]');
  capped.hidden = !climbs.capped;
  capped.textContent = filled(capped.dataset.capped, { count: climbs.capped });
  results.hidden = false;
}
