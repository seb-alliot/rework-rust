// The figures worked out from the settings of the tower while they are written: its rules,
// a reward and its merchant. The formulas are the bot's (`rpgTowerPolicy.ts`).
import { labeled } from 'kotbo/labeled';
import { filled, followed, written } from './writing.js';

// The settings shown on demand, and what they hold while they aren't.
export function dressMore(part) {
  const recap = part.querySelector('[data-recap]');
  const show = () => {
    recap.textContent = [...part.querySelectorAll('.field')].map((field) => labeled(field.querySelector('label').textContent.trim(), field.querySelector('input').value)).join(' · ');
  };
  part.addEventListener('input', show);
  show();
}
document.addEventListener('click', ({ target }) => {
  const opener = target.closest('[data-opens-more]');
  if (!opener) return;
  const opens = opener.getAttribute('aria-pressed') !== 'true';
  for (const part of document.querySelectorAll('details[data-more]')) part.open = opens;
  opener.setAttribute('aria-pressed', String(opens));
  opener.textContent = opens ? opener.dataset.lessText : opener.dataset.opensMore;
});
// The browser can't lead to a refused field it doesn't show.
document.addEventListener('invalid', ({ target }) => target.closest('details')?.setAttribute('open', ''), { capture: true });

const ATTACK = 20;
const FOE = { health: 70, attack: 13 };
const STEEP_FLOORS = 24;

export function dressRules(rules) {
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

export function dressReward(reward) {
  const { maxPurchases, limitPeriod } = reward.elements;
  if (!limitPeriod) return;
  // Without a most, there is nothing to count again.
  followed(reward, () => {
    limitPeriod.disabled = !(Number(maxPurchases.value) > 0);
  });
}

export function dressMerchant(merchant) {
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
