// The drops that fell: who claimed each one, asked when its row is opened. One is
// open at a time.
const PART = 'drops-history';
/** The drop whose winners are shown, kept through a part drawn again. */
let opened = null;
document.addEventListener('kotbo:leaves', () => { opened = null; });

const rowOf = (id) => [...document.querySelectorAll(`#${PART} [data-drop]`)].find((row) => row.dataset.drop === id);
const buttonOf = (id) => rowOf(id)?.querySelector('[data-shows-winners]');

function close(id) {
  document.getElementById(`drop-winners-${id}`)?.remove();
  buttonOf(id)?.setAttribute('aria-expanded', 'false');
  if (opened === id) opened = null;
}

function open(id) {
  if (opened) close(opened);
  const button = buttonOf(id);
  if (!button) return;
  opened = id;
  button.setAttribute('aria-expanded', 'true');
  // Its `hx-get` puts them under the row.
  window.htmx?.process(button);
  window.htmx?.trigger(button, 'winners');
}

document.addEventListener('click', ({ target }) => {
  const toggle = target.closest('[data-shows-winners]');
  if (!toggle) return;
  const { drop } = toggle.closest('[data-drop]').dataset;
  if (opened === drop) close(drop);
  else open(drop);
});

const askedBy = (event) => event.detail.requestConfig?.elt.closest?.('[data-shows-winners]')?.closest('[data-drop]')?.dataset.drop;
// Closed again before they came: they stay out.
document.addEventListener('htmx:beforeSwap', (event) => {
  const drop = askedBy(event);
  if (drop && drop !== opened) event.detail.shouldSwap = false;
});
// Not read: the page says why, and the row can be opened again.
document.addEventListener('htmx:afterRequest', (event) => {
  const drop = askedBy(event);
  if (drop && drop === opened && !event.detail.successful) close(drop);
});

document.addEventListener('kotbo:added', ({ target }) => {
  // The link that asked for older drops is gone: the first of them takes over.
  if (target.matches(`#${PART} [data-drop]`) && document.activeElement === document.body) target.querySelector('button')?.focus({ preventScroll: true });
  // Another filter, a drop that just fell or the page saved: a drop still open may
  // have been claimed again since.
  const shown = opened;
  if (!shown || document.getElementById(`drop-winners-${shown}`)) return;
  if (target.id !== PART && !target.querySelector(`#${PART}`)) return;
  opened = null;
  open(shown);
});
