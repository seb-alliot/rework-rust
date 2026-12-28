// The tower besides its floors: the section opened last, the figures worked out from
// its settings, and the climbs played by the bot. The formulas are the bot's
// (`rpgTowerPolicy.ts`). Its sections are drawn again in place: each is dressed as it
// comes.
import { bodyOf, forgetParked, isEdited, markSaved, parkedForms } from 'kotbo/actions';
import { labeled } from 'kotbo/labeled';
import { asks } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { showPart } from 'kotbo/show';

const written = (value) => value.toLocaleString(document.documentElement.lang);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

// The next visit starts where this one ended.
function keepPlace({ dataset: { towerPlace } }) {
  const kept = `kotbo_tower_nav_${location.pathname.split('/')[2]}`;
  try {
    const last = JSON.parse(localStorage.getItem(kept));
    if (location.search || !last?.view) {
      localStorage.setItem(kept, towerPlace);
      return;
    }
    const address = `${location.pathname}?${new URLSearchParams(last)}`;
    history.replaceState(history.state, '', address);
    showPart(address, '#rpg');
  } catch {
    // Nothing can be kept: it starts from the first section.
  }
}

// The settings shown on demand, and what they hold while they aren't.
function dressMore(part) {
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

/** Calls `show` now, and once `dependent_fields.js` followed each change of `form`. */
function followed(form, show) {
  for (const type of ['input', 'change']) form.addEventListener(type, () => setTimeout(show));
  show();
}

const ATTACK = 20;
const FOE = { health: 70, attack: 13 };
const STEEP_FLOORS = 24;

function dressRules(rules) {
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

// --- The lasting upgrades --------------------------------------------------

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

function dressUpgrades(form) {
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

// --- What isn't saved yet --------------------------------------------------
// Both towers are one draft, whatever section it was written in: a bar sends all of it.

const bar = () => document.querySelector('#tower-draft');
/** What a form held when it was drawn. */
const asDrawn = new WeakMap();
const allParts = () => {
  const address = bar()?.getAttribute('action');
  const shown = [...document.querySelectorAll('form[data-keeps="quietly"]')];
  return [...shown, ...parkedForms()].filter((form) => form.getAttribute('action') === address);
};
const draftOf = (id) => allParts().find((form) => form.id === id);
const drafts = () => allParts().filter(isEdited);

/** The settings of `form` that changed: those of the clans one by one, the merchant and
 * the upgrades whole. */
function changesOf(form) {
  const settingsOf = ({ clan = {}, ...solo }) => {
    const settings = {};
    for (const [name, value] of Object.entries(solo)) (settings[name.split('_')[0]] ??= []).push(value);
    for (const [name, value] of Object.entries(clan)) settings[`clan.${name}`] = value;
    return settings;
  };
  const [before, now] = [settingsOf(asDrawn.get(form) ?? {}), settingsOf(bodyOf(form))];
  return Object.keys(now).filter((name) => JSON.stringify(before[name]) !== JSON.stringify(now[name])).length;
}

const isTurnedOn = (id) => draftOf(id)?.querySelector('[role="switch"]').checked;

function showHead(head) {
  const isClan = head.dataset.towerHead === 'clan';
  const isOn = isTurnedOn(isClan ? 'clan-tower-state' : 'tower-state');
  head.querySelector('[data-while-on]').hidden = !isOn;
  head.querySelector('[data-while-off]').hidden = isOn;
  const rules = draftOf(isClan ? 'clan-tower-rules' : 'tower-rules');
  if (!rules) return;
  const name = head.querySelector('[data-tower-name]');
  name.textContent = rules.elements[isClan ? 'clan.name' : 'name'].value || name.dataset.towerName;
  const emoji = !isClan && rules.querySelector('[data-emoji-field] [name="emoji"]');
  if (!emoji) return;
  const [picture, usual] = [head.querySelector('[data-tower-emoji]'), head.querySelector('[data-tower-icon]')];
  picture.hidden = !emoji.value.trim();
  usual.hidden = !picture.hidden;
  if (!picture.hidden) picture.replaceChildren(...emoji.closest('[data-emoji-field]').querySelector('[data-shown]').cloneNode(true).childNodes);
}

function showDraft() {
  const head = document.querySelector('[data-tower-head]');
  if (!head) return;
  if (bar()) showHead(head);
  const place = document.querySelector('[data-tower-changes]');
  if (place) {
    const count = drafts().reduce((sum, form) => sum + changesOf(form), 0);
    place.hidden = !count;
    place.querySelector('p').textContent = filled(place.dataset.towerChanges, { count });
  }
  // The tower of the clans is reached while it is on, saved or not.
  const isClanOn = isTurnedOn('clan-tower-state');
  if (isClanOn === undefined) return;
  for (const part of document.querySelectorAll('[data-clan-on]')) part.hidden = !isClanOn;
  for (const part of document.querySelectorAll('[data-clan-off]')) part.hidden = isClanOn;
  const tabs = head.querySelector('[data-clan-tabs]');
  if (tabs) tabs.hidden = !isClanOn;
  if (!isClanOn && head.dataset.towerHead === 'clan') tabs?.querySelector('a')?.click();
}
for (const type of ['input', 'change']) document.addEventListener(type, () => setTimeout(showDraft));

// As the Svelte page: a number of a list left empty has its least value.
const EMPTY = [[/^clan\.(podiumPoints|milestones)$/, '0'], [/^upgrades_\d+_(perLevel|maxLevel|baseCost)$/, '1'], [/^upgrades_\d+_costGrowthPercent$/, '0']];
let sent = [];
document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (target !== bar()) return;
  sent = drafts();
  const shown = [];
  for (const form of sent) {
    for (const [name, value] of new FormData(form)) {
      if (name === 'shown') shown.push(value);
      else if (!['csrf_token', 'runique_form'].includes(name)) detail.formData.append(name, value === '' ? EMPTY.find(([names]) => names.test(name))?.[1] ?? '' : value);
    }
  }
  detail.formData.set('shown', shown.join(','));
});

function forget(forms) {
  forgetParked(forms);
  for (const form of forms) if (form.isConnected) markSaved(form);
}

// Before the part is drawn again, which keeps what is still to save.
document.addEventListener('htmx:beforeOnLoad', ({ target, detail: { xhr, requestConfig } }) => {
  if (target === bar() && xhr.status < 400) forget(sent);
  // A reward being written is left with its panel.
  const reward = document.querySelector('#tower-reward');
  const isElsewhere = new URL(requestConfig.path, location.href).href !== location.href;
  if (reward && requestConfig.verb === 'get' && isElsewhere) markSaved(reward);
});

document.addEventListener('click', ({ target }) => {
  if (!target.closest('[data-discards]')) return;
  forget(drafts());
  showPart(location.pathname + location.search, '#rpg');
});

/** What has no place left: a deleted reward, or the whole draft once another tab of the
 * game is opened. */
function forgetLost() {
  const isTower = document.querySelector('[data-tower-place]');
  forgetParked(parkedForms().filter((form) => form.dataset.keeps === 'quietly' && (!isTower || form.id === 'tower-reward')));
}

function dressReward(reward) {
  const { maxPurchases, limitPeriod } = reward.elements;
  if (!limitPeriod) return;
  // Without a most, there is nothing to count again.
  followed(reward, () => {
    limitPeriod.disabled = !(Number(maxPurchases.value) > 0);
  });
}

function dressMerchant(merchant) {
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

document.addEventListener('submit', async (event) => {
  const simulator = event.target;
  if (!simulator.matches('[data-tower-simulator]')) return;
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
  // Another section was opened meanwhile.
  if (!results) return;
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

const DRESSES = {
  '[data-tower-place]': keepPlace,
  'details[data-more]': dressMore,
  '#tower-rules': dressRules,
  '#tower-upgrades': dressUpgrades,
  '#tower-reward': dressReward,
  '#tower-merchant': dressMerchant,
};
const dressed = new WeakSet();
function dress() {
  for (const [wanted, dressOne] of Object.entries(DRESSES)) {
    for (const element of document.querySelectorAll(wanted)) {
      if (dressed.has(element)) continue;
      dressed.add(element);
      dressOne(element);
    }
  }
  forgetLost();
  for (const form of allParts()) if (!asDrawn.has(form)) asDrawn.set(form, bodyOf(form));
  showDraft();
}
dress();
document.addEventListener('kotbo:added', dress);
