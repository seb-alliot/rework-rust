// The page of the recruitment. The list, its filters and the open candidature
// are in the address: `live_parts.js` reads the parts again, this script asks
// for them when a filter changes or a key moves along the list. It also saves
// the notes when their field is left, shapes what the dialogs send, and shows
// the key and the script of a form of Google.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { show } from 'kotbo/live-parts';

const SEARCH_WAIT = 250;
const PLACEHOLDER = 'YOUR_API_KEY';

// The filters.
const filters = () => [...document.querySelectorAll('.rc__tools [data-filter]')];

function applyFilters() {
  const address = new URL(location.href);
  for (const { name, value } of filters()) {
    if (value) address.searchParams.set(name, value);
    else address.searchParams.delete(name);
  }
  show(address.pathname + address.search);
}

let waiting;
document.addEventListener('input', ({ target }) => {
  if (!target.matches('.rc__tools input[data-filter]')) return;
  clearTimeout(waiting);
  waiting = setTimeout(applyFilters, SEARCH_WAIT);
});
document.addEventListener('change', ({ target }) => {
  if (target.matches('.rc__tools select[data-filter]')) applyFilters();
});

// The list keeps its place when it is drawn again.
let scrolled = 0;
document.addEventListener('scroll', ({ target }) => {
  if (target.matches?.('.rc-list')) scrolled = target.scrollTop;
}, { capture: true, passive: true });

function showOpenRow() {
  const list = document.querySelector('.rc-list');
  if (!list) return;
  list.scrollTop = scrolled;
  const row = list.querySelector('[aria-current]');
  if (!row) return;
  // Within the list only: the page itself doesn't move.
  const { top, bottom } = row.getBoundingClientRect();
  const around = list.getBoundingClientRect();
  if (top < around.top) list.scrollTop -= around.top - top;
  else if (bottom > around.bottom) list.scrollTop += bottom - around.bottom;
}
showOpenRow();

document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id !== 'rc-board') return;
  // A link of the part may have dropped the filters.
  const asked = new URLSearchParams(location.search);
  for (const field of filters()) if (field !== document.activeElement) field.value = asked.get(field.name) ?? '';
  showOpenRow();
});

// J and K anywhere, the arrows in the list.
function move(step) {
  const rows = [...document.querySelectorAll('.rc-row')];
  if (!rows.length) return;
  const at = rows.findIndex((row) => row.hasAttribute('aria-current'));
  const next = rows[Math.min(rows.length - 1, Math.max(0, at + step))];
  if (next !== rows[at]) next.click();
}

document.addEventListener('keydown', (event) => {
  if (document.querySelector('dialog[open], [popover]:popover-open')) return;
  const arrow = event.target.closest?.('.rc-list') && { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (arrow) {
    event.preventDefault();
    move(arrow);
    return;
  }
  if (event.metaKey || event.ctrlKey || event.altKey) return;
  if (event.target.closest?.('input, textarea, select, [contenteditable="true"]')) return;
  if (event.key === 'j') move(1);
  else if (event.key === 'k') move(-1);
});

// The notes, saved when their field is left.
const sayUnder = (field, text) => {
  if (field.isConnected) document.getElementById(`${field.id}-help`).textContent = text;
};
document.addEventListener('input', ({ target }) => {
  if (target.matches('[data-notes]')) sayUnder(target, target.dataset.hint);
});
document.addEventListener('change', async ({ target }) => {
  if (!target.matches('[data-notes]') || target.readOnly) return;
  const { notes: writes, status, saving, saved, hint } = target.dataset;
  sayUnder(target, saving);
  try {
    await send(...writes.split(' ', 2), { action: 'status_update', status, notes: target.value });
    sayUnder(target, saved);
  } catch ({ reason }) {
    sayUnder(target, hint);
    notices.error((typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
  }
});

// The grades are those of the hierarchy picked, the lowest one first.
document.addEventListener('change', ({ target }) => {
  if (target.id !== 'rc-hierarchy') return;
  const grades = JSON.parse(target.dataset.grades)[target.value] ?? [];
  const grade = document.getElementById('rc-grade');
  grade.replaceChildren(grade.options[0], ...grades.map((name) => new Option(name, name)));
  grade.value = grades[0] ?? '';
  grade.disabled = !target.value;
  document.getElementById('rc-grade-field').hidden = !target.value;
});

// What the dialogs send. The event doesn't bubble: it is caught on its way down.
document.addEventListener('kotbo:write', ({ target, detail }) => {
  const [body] = detail.bodies;
  for (const field of target.querySelectorAll('[data-trimmed]')) body[field.name] = field.value.trim();
  if (target.id === 'rc-accept-form') {
    // The tutor is a second write, once the candidature is accepted.
    const { tutorUserId } = body;
    delete body.tutorUserId;
    if (tutorUserId) detail.bodies.push({ action: 'assign_tutor', tutorUserId });
  }
  if (target.id === 'rc-new-form-form') {
    body.structure = {
      title: body.name,
      description: target.elements.description.value,
      type: 'google',
      fields: JSON.parse(target.dataset.firstQuestions),
    };
  }
}, { capture: true });

// The keys made since the page opened: the server never gives them again.
const fresh = new Map();

function showKey(form, key) {
  if (!key) return;
  fresh.set(form, key);
  document.getElementById('rc-key-code').textContent = key;
  document.getElementById('rc-key').showModal();
}

document.addEventListener('kotbo:written', ({ target, detail: { answer } }) => {
  if (target.id === 'rc-new-form-form') {
    target.closest('dialog').close();
    target.reset();
    showKey(answer?.form?.id, answer?.apiKey?.key || answer?.apiKey);
  } else if (target.dataset?.keyOf) showKey(target.dataset.keyOf, answer?.apiKey);
  // A decision that leaves the candidature as it was leaves its part too.
  else target.closest?.('#rc-board dialog')?.close();
});

// A click around the key doesn't close it: it is shown once.
document.getElementById('rc-key')?.addEventListener('click', (event) => {
  if (event.target === event.currentTarget) event.stopPropagation();
});

// The script of a form, with its key when it was made here.
const saveStep = document.querySelector('[data-save-step]');
if (saveStep) {
  const isApple = /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent);
  saveStep.textContent = saveStep.dataset.saveStep.replace('{mod}', isApple ? '⌘' : 'Ctrl');
}

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('button[data-script]');
  if (!button) return;
  const dialog = document.getElementById('rc-script');
  const about = dialog.querySelector('[data-script-of]');
  button.disabled = true;
  try {
    const response = await fetch(button.dataset.script);
    if (!response.ok) throw new Error(`${button.dataset.script}: ${response.status}`);
    const { script } = await response.json();
    const key = fresh.get(button.dataset.form);
    const shown = key ? script.replace(PLACEHOLDER, () => key) : script;
    document.getElementById('rc-script-code').textContent = shown;
    document.getElementById('rc-script-key-step').hidden = !shown.includes(PLACEHOLDER);
    dialog.querySelector('.modal__description').textContent = about.dataset.scriptOf.replace('{name}', () => button.dataset.name);
    dialog.showModal();
  } catch {
    notices.error(about.dataset.failed);
  } finally {
    button.disabled = false;
  }
});
