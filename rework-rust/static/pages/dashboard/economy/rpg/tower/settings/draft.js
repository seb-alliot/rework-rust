// What isn't saved yet. Both towers are one draft, whatever section it was written in: a
// bar sends all of it.
import { bodyOf, forgetParked, isEdited, markSaved, parkedForms } from 'kotbo/actions';
import { showPart } from 'kotbo/show';
import { filled } from './writing.js';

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

/** Keeps what the forms of a section just drawn hold, then says what changed. */
export function followDraft() {
  forgetLost();
  for (const form of allParts()) if (!asDrawn.has(form)) asDrawn.set(form, bodyOf(form));
  showDraft();
}
