// The board of a list. Its cards are filtered here, without asking the server;
// cards and steps are moved with the mouse, the server drawing the board again once
// it took the move. Also: the form of a step is checked, and the one that adds a
// card under a step is shown.
import { notices } from 'kotbo/notices';
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';

onPage('#dl', (_, signal) => {
  const search = () => document.getElementById('dl-search');
  const mine = () => document.getElementById('dl-mine');
  const stepsOf = () => [...document.querySelectorAll('.dl-step')];
  const cardsOf = (step) => [...step.querySelectorAll('.dl-card')];

  /** Sends what a menu would, from its form. */
  function ask(address) {
    const button = document.createElement('button');
    button.type = 'submit';
    button.setAttribute('formaction', address);
    document.getElementById('dl-deeds').append(button);
    button.click();
    button.remove();
  }

  // A card or a step the server refused to move comes back to its place.
  document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
    if (target.id === 'dl-deeds' && !detail.successful) show(location.href, { isAsked: false });
  }, { signal });

  // The filters.
  const isFiltering = () => Boolean(search()?.value.trim() || mine()?.checked);

  function applyFilters() {
    if (!search()) return;
    const asked = search().value.trim().toLowerCase();
    const filtering = isFiltering();
    for (const step of stepsOf()) {
      let shown = 0;
      for (const card of cardsOf(step)) {
        const matches = (!mine().checked || 'mine' in card.dataset)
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
  document.addEventListener('input', ({ target }) => {
    if (target.id === 'dl-search' || target.id === 'dl-mine') applyFilters();
  }, { signal });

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
  document.addEventListener('kotbo:saved', ({ target }) => {
    hasAdded = Boolean(target.matches?.('.dl-add'));
  }, { signal });
  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (target.id !== 'dl-board' && target.id !== 'doing-lists') return;
    applyFilters();
    showAdding(hasAdded);
    hasAdded = false;
  }, { signal });

  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || !event.target.closest?.('.dl-add')) return;
    addingIn = null;
    showAdding();
  }, { signal });

  // A field that must hold more than spaces: its form isn't sent without.
  document.addEventListener('submit', (event) => {
    const field = event.target.querySelector('[data-filled]');
    if (!field || field.value.trim()) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal });

  // The form of a step is checked before it goes.
  document.addEventListener('submit', (event) => {
    const form = event.target;
    if (form.id !== 'dl-step-form') return;
    const error = document.getElementById('dl-step-error');
    const isNamed = Boolean(form.elements.name.value.trim());
    error.textContent = isNamed ? '' : form.dataset.nameNeeded;
    error.hidden = isNamed;
    if (isNamed) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal });

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-does]');
    if (!button) return;
    const step = button.closest('.dl-step');
    switch (button.dataset.does) {
      case 'add-card': addingIn = step.dataset.step; showAdding(); break;
      case 'cancel-add': addingIn = null; showAdding(); break;
      default:
    }
  }, { signal });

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
  }, { signal });
  document.addEventListener('dragend', endDrag, { signal });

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
  }, { signal });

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
      if (rest.some((step, at) => step !== steps[at])) moveStep(element, rest);
    }
  }, { signal });

  /** Puts the card at `index` of the step, counted with the card still in place. */
  function moveCard(card, step, index) {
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
    const { here } = document.querySelector('.dl-board').dataset;
    ask(`${here}/cards/${encodeURIComponent(card.dataset.card)}/to/${encodeURIComponent(step.dataset.step)}?index=${target}`);
  }

  /** Puts the step where `ordered` has it. */
  function moveStep(step, ordered) {
    const board = document.querySelector('.dl-board');
    board.prepend(...ordered);
    ask(`${board.dataset.here}/steps/${encodeURIComponent(step.dataset.step)}/to/${ordered.indexOf(step)}`);
  }
});
