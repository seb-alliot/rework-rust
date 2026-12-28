// The studio of a tournament: each change of the format goes to the server, which
// answers the format drawn again with the board it gives; htmx puts it in place. Nothing is saved before
// the button.
//   data-sets="phases.0.source.last"  the setting a field writes in the state
//   data-on, data-off                 what a box or a radio writes, in JSON
//   data-numbers-list                 a list of numbers in one field
//   data-keeps-quiet                  the drawing doesn't depend on it
//   data-does="kind.0.SWISS"          a step, done by the server
const PATIENCE = 300;
/** Those of the studio shown. */
let place;
let form;
let submit;
let state;
let timer;
/** What is being written while the format is drawn again. */
let kept;
const drawn = () => place.querySelector('[data-state]');

/** Those without a number, or not yet: nothing changes. */
const NOTHING = Symbol('nothing');

function valueOf(field) {
  const { sets, on, off } = field.dataset;
  if (field.type === 'radio') return field.checked ? JSON.parse(on) : NOTHING;
  if (field.type === 'checkbox') return JSON.parse(field.checked ? on : off);
  if ('numbersList' in field.dataset) {
    return field.value.split(/[\s,;]+/).filter(Boolean).map(Number).filter(Number.isInteger);
  }
  if (field.type === 'number') {
    if (field.value === '' || !Number.isFinite(field.valueAsNumber)) return NOTHING;
    // The server brings it back within its limits.
    return Math.round(Math.min(Math.max(field.valueAsNumber, 0), 9999));
  }
  if (field.localName === 'select') return field.value === '' ? null : Number(field.value);
  return sets.endsWith('.name') ? field.value : NOTHING;
}

function write(field) {
  const value = valueOf(field);
  if (value === NOTHING) return false;
  const path = field.dataset.sets.split('.');
  const last = path.pop();
  path.reduce((part, key) => part[key], state)[last] = value;
  return true;
}

/** The votes have a button for each player: too many don't fit. */
function checkVotes() {
  const votes = form.elements.voteMinutes;
  const isRefused = 'lobbyTooBig' in drawn().dataset && !votes.matches(':disabled');
  votes.setCustomValidity(isRefused ? form.dataset.lobbyRefused : '');
  votes.dispatchEvent(new Event('focusout', { bubbles: true }));
}

function keep() {
  const { activeElement } = document;
  const isInside = place.contains(activeElement);
  const { id, value, selectionStart, selectionEnd } = isInside ? activeElement : {};
  const scrolls = new Map([...place.querySelectorAll('[data-keeps-scroll]')].map((part) => [part.dataset.keepsScroll, part.scrollLeft]));
  kept = { id, value, selectionStart, selectionEnd, scrolls };
}

/** htmx gives the focus back by itself. */
function giveBack() {
  if (!kept) return;
  const { id, value, selectionStart, selectionEnd, scrolls } = kept;
  for (const [name, left] of scrolls) {
    const part = place.querySelector(`[data-keeps-scroll="${name}"]`);
    if (part) part.scrollLeft = left;
  }
  const again = id && document.getElementById(id);
  // What is being written stays as it is, even out of the limits.
  if (again && again.matches('input:not([type="radio"], [type="checkbox"])') && again.value !== value) {
    again.value = value;
    if (selectionStart != null) again.setSelectionRange(selectionStart, selectionEnd);
  }
}

function draw(step) {
  clearTimeout(timer);
  const url = new URL(place.dataset.drawsAt, location.href);
  url.searchParams.set('state', JSON.stringify(state));
  if (step) url.searchParams.set('step', step);
  // It stays off when the drawing fails: what would be saved isn't what is shown.
  submit.disabled = true;
  window.htmx.ajax('GET', `${url.pathname}${url.search}`, { source: place, target: place, swap: 'innerHTML' });
}

function drawLater() {
  clearTimeout(timer);
  // An answer on its way is already out of date.
  window.htmx.trigger(place, 'htmx:abort');
  submit.disabled = true;
  timer = setTimeout(draw, PATIENCE);
}

for (const [type, isBusy] of [['htmx:beforeRequest', true], ['htmx:afterRequest', false]]) {
  document.addEventListener(type, ({ target }) => {
    if (target !== place) return;
    if (isBusy) place.setAttribute('aria-busy', 'true');
    else place.removeAttribute('aria-busy');
  });
}
document.addEventListener('htmx:beforeSwap', ({ target }) => target === place && keep());

document.addEventListener('input', ({ target }) => {
  if (!place?.contains(target) || !target.matches('[data-sets]') || !write(target)) return;
  if (!('keepsQuiet' in target.dataset)) drawLater();
});
/** Left out of its limits: the field shows what is kept. */
document.addEventListener('focusout', ({ target }) => {
  if (!place?.contains(target)) return;
  const isKept = target.validity?.valid && (target.type !== 'number' || target.value !== '');
  if (target.matches('[data-sets]:not([data-keeps-quiet])') && !isKept) drawLater();
});
document.addEventListener('click', ({ target }) => {
  const button = target.closest('#studio-format [data-does]');
  if (button) draw(button.dataset.does);
});
// After `dependent_fields.js`, which turns the votes on and off.
document.addEventListener('change', ({ target }) => form && target.form === form && checkVotes());

/** The studio opens in place, and its format is drawn again. */
function connect(target) {
  const shown = document.getElementById('studio-format');
  if (shown === place && target !== place) return;
  const isRedrawn = shown === place;
  place = shown;
  form = document.getElementById('tournament-studio');
  if (!place) {
    clearTimeout(timer);
    return;
  }
  submit = document.querySelector('button[form="tournament-studio"][type="submit"]');
  state = JSON.parse(drawn().dataset.state);
  if (isRedrawn) giveBack();
  submit.disabled = false;
  checkVotes();
}
document.addEventListener('kotbo:replaced', ({ target }) => connect(target));
connect();
