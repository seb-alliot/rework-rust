// The lasting upgrades of the tower: a list, and the fields of the one that is open.
import { asks } from 'kotbo/notices';
import { filled, followed, written } from './writing.js';

const upgradesForm = () => document.querySelector('#tower-upgrades');
const panelOf = (at) => upgradesForm().querySelector(`[data-upgrade-panel="${at}"]`);
const fieldOf = (panel, name) => panel.querySelector(`[name="upgrades_${panel.dataset.upgradePanel}_${name}"]`);
/** The id of the one whose fields are shown: it stays open while its section is drawn again. */
let openedUpgrade = null;
document.addEventListener('kotbo:leaves', () => { openedUpgrade = null; });

function openUpgrade(id) {
  openedUpgrade = id;
  const form = upgradesForm();
  let isAny = false;
  for (const row of form.querySelectorAll('[data-upgrade]')) {
    const panel = panelOf(row.dataset.upgrade);
    const isOpen = fieldOf(panel, 'id').value === id;
    panel.hidden = !isOpen;
    row.querySelector('[data-opens-upgrade]').setAttribute('aria-pressed', String(isOpen));
    isAny ||= isOpen;
  }
  form.querySelector('[data-none-open]').hidden = isAny;
}

/** Writes again what the row and the head of a panel say of its fields. */
function showUpgrade(row) {
  const panel = panelOf(row.dataset.upgrade);
  const { summary, costs } = row.parentElement.dataset;
  const field = (name) => fieldOf(panel, name);
  const effect = field('effect').selectedOptions[0];
  const { unit, most, usualName } = effect.dataset;
  field('perLevel').closest('.field').querySelector('label').textContent = unit;
  field('perLevel').max = most;
  field('name').placeholder = usualName;
  const name = field('name').value || effect.textContent;
  for (const place of [row.querySelector('[data-row-name]'), panel.querySelector('.section-card__title')]) place.textContent = name;

  const icon = document.querySelector('[data-effect-icons]').content.querySelector(`[data-effect="${effect.value}"]`);
  const pictures = () => [...icon.cloneNode(true).childNodes];
  panel.querySelector('.section-card__icon').replaceChildren(...pictures());
  // Without a picker, its emoji can't change.
  if (field('emoji')) {
    const shown = field('emoji').value.trim() && panel.querySelector('[data-emoji-field] [data-shown]');
    row.querySelector('[data-row-emoji]').replaceChildren(...(shown ? [...shown.cloneNode(true).childNodes] : pictures()));
  }

  const levels = Math.max(1, field('maxLevel').valueAsNumber || 1);
  const costOf = (level) => written(Math.round(field('baseCost').value * (1 + field('costGrowthPercent').value / 100) ** level));
  row.querySelector('[data-row-summary]').textContent = filled(summary, { effect: effect.textContent, amount: written(Number(field('perLevel').value)), levels: field('maxLevel').value });
  row.querySelector('[data-row-costs]').textContent = levels > 1 ? `${costOf(0)} → ${costOf(levels - 1)}` : costOf(0);
  const list = Array.from({ length: Math.min(levels, 6) }, (_, level) => costOf(level)).join(' · ');
  panel.querySelector('[data-costs]').textContent = filled(costs, { list: levels > 6 ? `${list} …` : list });
  row.classList.toggle('tower-rows__off', !row.querySelector('[role="switch"]').checked);
}

/** Says how many there are, and tells the page that the form changed. */
function countUpgrades(form, change) {
  const count = form.querySelectorAll('[data-upgrade]').length;
  form.querySelector('[data-no-upgrade]').hidden = count > 0;
  const adds = form.querySelector('[data-adds-upgrade]');
  adds.disabled = count >= Number(adds.dataset.most);
  for (const badge of document.querySelectorAll('#rpg .tabs__tab[aria-current] .tabs__count, .tower-sections [aria-current] small')) {
    if (badge.closest('.tower-header')) continue;
    badge.textContent = Number(badge.textContent) + change;
  }
  form.dispatchEvent(new Event('change', { bubbles: true }));
}

export function dressUpgrades(form) {
  const rows = () => [...form.querySelectorAll('[data-upgrade]')];
  followed(form, () => rows().forEach(showUpgrade));
  const asked = rows().map(({ dataset }) => panelOf(dataset.upgrade)).find((panel) => !panel.hidden);
  openUpgrade(asked ? fieldOf(asked, 'id').value : openedUpgrade);
}

function addUpgrade(form) {
  const taken = [...form.querySelectorAll('[data-upgrade]')].map(({ dataset }) => Number(dataset.upgrade));
  const at = [...Array(taken.length + 1).keys()].find((place) => !taken.includes(place));
  const drawn = (part) => {
    const model = document.querySelector(`template[data-new-upgrade="${part}"]`);
    const place = document.createElement('template');
    place.innerHTML = model.innerHTML.replaceAll('__at__', at);
    return place.content.firstElementChild;
  };
  const [row, panel] = [drawn('row'), drawn('panel')];
  form.querySelector('[data-upgrades]').append(row);
  form.querySelector('[data-none-open]').before(panel);
  const id = `u${Date.now().toString(36)}`;
  fieldOf(panel, 'id').value = id;
  for (const added of [row, panel]) added.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  openUpgrade(id);
  countUpgrades(form, 1);
}

async function removeUpgrade(button) {
  const form = button.form;
  const panel = button.closest('[data-upgrade-panel]');
  const name = panel.querySelector('.section-card__title').textContent;
  if (!await asks(filled(button.dataset.removesUpgrade, { name }), { tone: 'danger' })) return;
  form.querySelector(`[data-upgrade="${panel.dataset.upgradePanel}"]`).remove();
  panel.remove();
  openUpgrade(null);
  countUpgrades(form, -1);
}

document.addEventListener('click', ({ target }) => {
  const row = target.closest('[data-opens-upgrade]')?.closest('[data-upgrade]');
  const adds = target.closest('[data-adds-upgrade]');
  const removes = target.closest('[data-removes-upgrade]');
  if (row) openUpgrade(fieldOf(panelOf(row.dataset.upgrade), 'id').value);
  else if (target.closest('[data-closes-upgrade]')) openUpgrade(null);
  else if (adds) addUpgrade(adds.form);
  else if (removes) removeUpgrade(removes);
});
