// The board of a list. Its cards are filtered here, without asking the server;
// cards and steps are moved with the mouse, the board being read again once the
// server took the move. Also: the form of a step, and the one that adds a card
// under a step.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { show } from 'kotbo/live-parts';

const search = document.getElementById('dl-search');
const mine = document.getElementById('dl-mine');
const stepsOf = () => [...document.querySelectorAll('.dl-step')];
const cardsOf = (step) => [...step.querySelectorAll('.dl-card')];
const tellWhy = ({ reason }) => notices.error((typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
const readAgain = () => show(location.href, { isAsked: false });

// The filters.
const isFiltering = () => Boolean(search.value.trim()) || mine.checked;

function applyFilters() {
  const asked = search.value.trim().toLowerCase();
  const filtering = isFiltering();
  for (const step of stepsOf()) {
    let shown = 0;
    for (const card of cardsOf(step)) {
      const matches = (!mine.checked || 'mine' in card.dataset)
        && (!asked || card.dataset.searched.split('\n').some((text) => text.includes(asked)));
      card.hidden = !matches;
      if (matches) shown += 1;
      // Dropped in a filtered view, a card would land where nobody sees.
      if (card.hasAttribute('draggable')) card.draggable = !filtering;
    }
    const empty = step.querySelector('.dl-step__empty');
    empty.hidden = shown > 0;
    empty.textContent = filtering ? empty.dataset.noMatch : empty.dataset.empty;
  }
  const hint = document.getElementById('dl-filtering');
  if (hint) hint.hidden = !filtering;
}
search.addEventListener('input', applyFilters);
mine.addEventListener('change', applyFilters);

// The card being added: its form stays open from one card to the next.
let addingIn = null;

function showAdding(focuses = true) {
  for (const step of stepsOf()) {
    const form = step.querySelector('.dl-add');
    if (!form) continue;
    form.hidden = step.dataset.step !== addingIn;
    form.nextElementSibling.hidden = !form.hidden;
    if (!form.hidden && focuses) form.elements.title.focus();
  }
}

// After a card was added, the field is ready for the next one.
let hasAdded = false;
document.addEventListener('kotbo:written', ({ target }) => {
  hasAdded = Boolean(target.matches?.('.dl-add'));
});
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id !== 'dl-board') return;
  applyFilters();
  showAdding(hasAdded);
  hasAdded = false;
});

document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || !event.target.closest?.('.dl-add')) return;
  addingIn = null;
  showAdding();
});

// A field that must hold more than spaces: its form isn't sent without.
document.addEventListener('submit', (event) => {
  const field = event.target.querySelector('[data-filled]');
  if (!field || field.value.trim()) return;
  event.preventDefault();
  event.stopPropagation();
}, { capture: true });

// The form of a step.
const stepDialog = document.getElementById('dl-step-dialog');
const stepForm = document.getElementById('dl-step-form');

function openStep(step) {
  const { api, titleNew, titleChanged } = stepForm.dataset;
  stepForm.reset();
  stepForm.dataset.writes = step ? `PATCH ${api}/${encodeURIComponent(step.id)}` : `POST ${api}`;
  stepForm.elements.name.value = step?.name ?? '';
  stepForm.elements.wipLimit.value = step?.wipLimit ?? '';
  stepForm.elements.isDone.checked = Boolean(step?.isDone);
  stepDialog.querySelector('.modal__title').textContent = step ? titleChanged : titleNew;
  document.getElementById('dl-step-error').hidden = true;
  stepDialog.showModal();
}

stepForm?.addEventListener('submit', (event) => {
  const error = document.getElementById('dl-step-error');
  const isNamed = Boolean(stepForm.elements.name.value.trim());
  error.textContent = isNamed ? '' : stepForm.dataset.nameNeeded;
  error.hidden = isNamed;
  if (isNamed) return;
  event.preventDefault();
  event.stopPropagation();
}, { capture: true });

stepForm?.addEventListener('kotbo:write', ({ detail }) => {
  const limit = Number(stepForm.elements.wipLimit.value);
  detail.bodies[0] = {
    name: stepForm.elements.name.value,
    wipLimit: limit > 0 ? Math.floor(limit) : null,
    isDone: stepForm.elements.isDone.checked,
  };
});
stepForm?.addEventListener('kotbo:written', () => stepDialog.close());

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-does]');
  if (!button) return;
  const step = button.closest('.dl-step');
  switch (button.dataset.does) {
    case 'add-step': openStep(); break;
    case 'edit-step': openStep(JSON.parse(step.dataset.saved)); break;
    case 'add-card': addingIn = step.dataset.step; showAdding(); break;
    case 'cancel-add': addingIn = null; showAdding(); break;
    default:
  }
});

// Moving with the mouse: a card among the cards, a step among the steps.
let dragged = null;
let cardAt = null;
let stepAt = null;

function markDrop() {
  for (const marked of document.querySelectorAll('.dl-card--drop, .dl-step--drop')) marked.classList.remove('dl-card--drop', 'dl-step--drop');
  document.querySelector('.dl-drop-end')?.remove();
  if (dragged?.kind === 'step' && stepAt !== null) stepsOf()[stepAt]?.classList.add('dl-step--drop');
  if (dragged?.kind !== 'card' || !cardAt) return;
  const under = cardsOf(cardAt.step)[cardAt.index];
  if (under) under.classList.add('dl-card--drop');
  else {
    const end = document.createElement('div');
    end.className = 'dl-drop-end';
    end.setAttribute('aria-hidden', 'true');
    cardAt.step.querySelector('.dl-step__empty').before(end);
  }
}

function endDrag() {
  dragged?.element.classList.remove('dl-dragged');
  dragged = null;
  cardAt = null;
  stepAt = null;
  markDrop();
}

document.addEventListener('dragstart', (event) => {
  const card = event.target.closest?.('.dl-card');
  const step = event.target.closest?.('.dl-step__head')?.closest('.dl-step');
  if (!card && !step) return;
  dragged = card ? { kind: 'card', id: card.dataset.card, element: card } : { kind: 'step', id: step.dataset.step, element: step };
  event.dataTransfer.setData('text/plain', dragged.id);
  event.dataTransfer.effectAllowed = 'move';
  dragged.element.classList.add('dl-dragged');
});
document.addEventListener('dragend', endDrag);

document.addEventListener('dragover', (event) => {
  const step = dragged && event.target.closest?.('.dl-step');
  if (!step) return;
  event.preventDefault();
  if (dragged.kind === 'step') stepAt = stepsOf().indexOf(step);
  else {
    const card = event.target.closest('.dl-card');
    if (card) {
      // Before the card in its upper half, after it in the lower one.
      const { top, height } = card.getBoundingClientRect();
      const index = cardsOf(step).indexOf(card);
      cardAt = { step, index: event.clientY > top + height / 2 ? index + 1 : index };
    } else if (cardAt?.step !== step) cardAt = { step, index: cardsOf(step).length };
  }
  markDrop();
});

document.addEventListener('drop', (event) => {
  if (!dragged || !event.target.closest?.('.dl-step')) return;
  event.preventDefault();
  const { kind, element } = dragged;
  const [toCard, toStep] = [cardAt, stepAt];
  endDrag();
  if (kind === 'card' && toCard) moveCard(element, toCard.step, toCard.index);
  if (kind === 'step' && toStep !== null) {
    const steps = stepsOf();
    const rest = steps.filter((step) => step !== element);
    rest.splice(toStep, 0, element);
    if (rest.some((step, at) => step !== steps[at])) orderSteps(rest);
  }
});

/** Puts the card at `index` of the step, counted with the card still in place. */
async function moveCard(card, step, index) {
  const ordered = cardsOf(step);
  let target = index;
  if (card.closest('.dl-step') === step) {
    const from = ordered.indexOf(card);
    if (from < target) target -= 1;
    if (from === target) return;
  } else if (Number(step.dataset.limit) && ordered.length >= Number(step.dataset.limit)) {
    notices.error(step.dataset.full);
    return;
  }
  // Shown at once; the server's answer draws the board again.
  const rest = ordered.filter((other) => other !== card);
  (rest[target] ?? step.querySelector('.dl-step__empty')).before(card);
  const { api } = document.querySelector('.dl-board').dataset;
  try {
    await send('PATCH', `${api}/items/${encodeURIComponent(card.dataset.card)}`, { columnId: step.dataset.step, index: target });
  } catch (refusal) {
    tellWhy(refusal);
  }
  readAgain();
}

async function orderSteps(steps) {
  const board = document.querySelector('.dl-board');
  steps[0].parentElement.prepend(...steps);
  try {
    await send('PUT', `${board.dataset.api}/columns/order`, { ids: steps.map((step) => step.dataset.step) });
  } catch (refusal) {
    tellWhy(refusal);
  }
  readAgain();
}
