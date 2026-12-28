// What the cell words for itself, a block saved at a time: the server gives the
// lines added, and the block as it was kept. The other tabs were written with the
// words of before: leaving this one after a change reads the page again.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';
import { shownTab } from './shown_tab.js';

onPage('#wb-custom', (own, signal) => {
  let isChanged = false;

  const linesIn = (list) => list.querySelectorAll(':scope > [data-line]').length;

  /** What may be added to each list, and saved, given what it holds. */
  function settle() {
    for (const block of own.querySelectorAll('form[id^="wb-own-"]')) {
      const lines = block.querySelector(`#${CSS.escape(block.id)}-lines`);
      const counted = linesIn(lines);
      block.querySelector('.wb-block__foot [data-adds]').disabled = counted >= Number(lines.dataset.most);
      block.querySelector('[data-saves]').disabled = 'needsOne' in block.dataset && counted === 0;
    }
    for (const tasks of own.querySelectorAll('[data-plan-of] .wb-steps')) {
      tasks.closest('[data-line]').querySelector('[data-adds]').disabled = linesIn(tasks) >= Number(tasks.dataset.most);
    }
  }

  /** A category starts a case with one of the plans saved: those just kept. */
  function offerPlans() {
    const plans = [...own.querySelectorAll('#wb-own-taskPlans-lines > [data-plan-of]')]
      .map((plan) => [plan.querySelector('[data-names-line]').value, plan.dataset.planOf]);
    for (const select of own.querySelectorAll('[data-plan]')) {
      const picked = select.value;
      select.replaceChildren(select.options[0], ...plans.map(([label, id]) => new Option(label, id)));
      select.value = plans.some(([, id]) => id === picked) ? picked : '';
      select.hidden = plans.length === 0;
    }
  }

  own.addEventListener('kotbo:added', ({ target }) => {
    if (target.id === 'wb-own-taskPlans') offerPlans();
    if (target.matches('[data-line]')) target.querySelector('[data-names-line]').focus();
    settle();
  });
  own.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-does="line-remove"]')) return;
    target.closest('[data-line]').remove();
    settle();
  });
  own.addEventListener('input', ({ target }) => {
    if (!target.matches('[data-names-line]')) return;
    target.parentElement.querySelector('[data-does="line-remove"]').setAttribute('aria-label', own.dataset.removes.replace('{name}', target.value));
  });

  const readyToTake = (source) => {
    source.querySelector('[type="submit"]').disabled = !source.querySelector('input:checked');
  };
  own.addEventListener('change', ({ target }) => {
    const source = target.closest('[data-source]');
    if (source) readyToTake(source);
  });
  // Refused, what was picked stays to ask again.
  document.addEventListener('wb:words-changed', ({ target }) => {
    isChanged = true;
    if (!target.matches('[data-source]')) return;
    target.reset();
    readyToTake(target);
  }, { signal });
  settle();

  // The other tabs still show the words of before.
  function leave() {
    const shown = shownTab();
    if (isChanged && shown !== 'custom') openPage(`${location.pathname}?${new URLSearchParams({ tab: shown })}`);
  }
  document.addEventListener('click', ({ target }) => {
    if (target.closest('#wb [role="tab"], [data-shows-tab]')) queueMicrotask(leave);
  }, { signal });
  document.addEventListener('keyup', ({ target }) => {
    if (target.closest?.('#wb [role="tab"]')) leave();
  }, { signal });
});
