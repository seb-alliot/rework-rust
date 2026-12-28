// The filters of the list of the automations, applied in the browser as
// `Workflows.svelte` does: they stay as they are when htmx draws the list again, and
// when the editor is left.
import { onPage } from 'kotbo/page';
import { kept } from './kept_filters.js';

function show() {
  const bar = document.querySelector('[data-wf-filters]');
  if (!bar) return;
  const field = document.getElementById('wf-search');
  if (field.value !== kept.words) field.value = kept.words;
  for (const button of bar.querySelectorAll('[data-wf-state]')) {
    const isOn = button.dataset.wfState === kept.state;
    button.classList.toggle('is-on', isOn);
    button.ariaPressed = String(isOn);
  }
  const cards = document.querySelector('[data-wf-cards]');
  if (!cards) return;
  const asked = kept.words.trim().toLowerCase();
  for (const card of cards.children) {
    card.hidden = (kept.state !== 'all' && card.dataset.state !== kept.state) || !card.dataset.words.includes(asked);
  }
  const isNone = [...cards.children].every(({ hidden }) => hidden);
  cards.hidden = isNone;
  document.querySelector('[data-wf-none]').hidden = !isNone;
}

document.addEventListener('input', ({ target }) => {
  if (target.id !== 'wf-search') return;
  kept.words = target.value;
  show();
});
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-wf-state]');
  if (!button) return;
  kept.state = button.dataset.wfState;
  show();
});
// Before the new list is painted.
document.addEventListener('htmx:afterSwap', show);
onPage('[data-workflow-app]', () => {
  // The browser may fill the search again as it opens the page.
  kept.words ||= document.getElementById('wf-search')?.value ?? '';
  show();
});

// "Show the failures" leads to the journal once it is filtered.
document.addEventListener('htmx:afterSettle', ({ detail }) => {
  if (!detail.requestConfig.elt.matches('[data-shows-failures]')) return;
  document.getElementById('wf-runs').scrollIntoView({ behavior: 'smooth', block: 'start' });
});
