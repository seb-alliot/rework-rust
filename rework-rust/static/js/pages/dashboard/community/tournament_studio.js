// The studio of a tournament: each change of the format goes to the server, which
// answers the format drawn again with the board it gives. Nothing is saved before
// the button.
//   data-sets="phases.0.source.last"  the setting a field writes in the state
//   data-on, data-off                 what a box or a radio writes, in JSON
//   data-numbers-list                 a list of numbers in one field
//   data-keeps-quiet                  the drawing doesn't depend on it
//   data-does="kind.0.SWISS"          a step, done by the server
import { notices } from 'kotbo/notices';
import { applyComputedStyles } from 'kotbo/styles';

const PATIENCE = 300;
const place = document.getElementById('studio-format');
const form = document.getElementById('tournament-studio');
const submit = document.querySelector('button[form="tournament-studio"][type="submit"]');
const drawn = () => place.querySelector('[data-state]');

let state = JSON.parse(drawn().dataset.state);
let asked = 0;
let timer;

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

function replace(html) {
  const { activeElement } = document;
  const isInside = place.contains(activeElement);
  const { id, value, selectionStart, selectionEnd } = isInside ? activeElement : {};
  const scrolls = new Map([...place.querySelectorAll('[data-keeps-scroll]')].map((part) => [part.dataset.keepsScroll, part.scrollLeft]));
  place.innerHTML = html;
  applyComputedStyles(place);
  place.dispatchEvent(new Event('kotbo:drawn', { bubbles: true }));
  for (const [name, left] of scrolls) {
    const part = place.querySelector(`[data-keeps-scroll="${name}"]`);
    if (part) part.scrollLeft = left;
  }
  const again = id && document.getElementById(id);
  if (!again) return;
  // What is being written stays as it is, even out of the limits.
  if (again.matches('input:not([type="radio"], [type="checkbox"])')) again.value = value;
  again.focus({ preventScroll: true });
  if (selectionStart != null) again.setSelectionRange(selectionStart, selectionEnd);
}

async function draw(step) {
  clearTimeout(timer);
  const turn = ++asked;
  const url = new URL(place.dataset.drawsAt, location.href);
  url.searchParams.set('state', JSON.stringify(state));
  if (step) url.searchParams.set('step', step);
  submit.disabled = true;
  place.setAttribute('aria-busy', 'true');
  const html = await fetch(url).then((response) => (response.ok ? response.text() : null)).catch(() => null);
  // Something else changed meanwhile: its own answer comes.
  if (turn !== asked) return;
  place.removeAttribute('aria-busy');
  if (html === null) {
    // The button stays off: what would be saved isn't what is shown.
    notices.error(document.body.dataset.saveFailed);
    return;
  }
  replace(html);
  state = JSON.parse(drawn().dataset.state);
  submit.disabled = false;
  checkVotes();
}

function drawLater() {
  clearTimeout(timer);
  // An answer on its way is already out of date.
  asked += 1;
  submit.disabled = true;
  timer = setTimeout(draw, PATIENCE);
}

place.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-sets]') || !write(target)) return;
  if (!('keepsQuiet' in target.dataset)) drawLater();
});
/** Left out of its limits: the field shows what is kept. */
place.addEventListener('focusout', ({ target }) => {
  const isKept = target.validity?.valid && (target.type !== 'number' || target.value !== '');
  if (target.matches('[data-sets]:not([data-keeps-quiet])') && !isKept) drawLater();
});
place.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-does]');
  if (button) draw(button.dataset.does);
});
// After `dependent_fields.js`, which turns the votes on and off.
document.addEventListener('change', ({ target }) => target.form === form && checkVotes());
checkVotes();
