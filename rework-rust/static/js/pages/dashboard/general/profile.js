// The profile of a member: the manager's note and the resignation are sent
// trimmed and refused when blank, the form of a resignation and the one of an
// API key open on their button, and a new key is shown once, above the list
// `live_parts.js` reads again.
import { notices } from 'kotbo/notices';
import 'kotbo/live-parts';

/** Refuses a form whose field `name` is blank, before anything is written. */
function needs(form, name) {
  form?.addEventListener('submit', (event) => {
    const field = form.elements[name];
    if (field.value.trim()) return;
    event.preventDefault();
    event.stopPropagation();
    field.focus();
  }, true);
}

/** Sends the texts of `names` without the blanks around them. */
function trims(form, names) {
  form?.addEventListener('kotbo:write', ({ detail }) => {
    for (const body of detail.bodies) {
      for (const name of names) if (typeof body[name] === 'string') body[name] = body[name].trim();
    }
  });
}

const note = document.getElementById('pf-note-form');
needs(note, 'content');
trims(note, ['content', 'title']);

// The resignation.
const resignation = document.getElementById('pf-resign');
const asksToResign = document.getElementById('btn-open-resignation');
needs(resignation, 'reason');
trims(resignation, ['reason']);
if (resignation) {
  const reason = resignation.elements.reason;
  const count = document.getElementById('pf-resign-count');
  const open = (isOpen) => {
    resignation.hidden = !isOpen;
    asksToResign.hidden = isOpen;
    if (isOpen) reason.focus();
  };
  asksToResign.addEventListener('click', () => open(true));
  document.getElementById('pf-resign-cancel').addEventListener('click', () => {
    reason.value = '';
    count.textContent = '0';
    open(false);
  });
  reason.addEventListener('input', () => { count.textContent = reason.value.length; });
}

// The API keys.
const keyForm = document.getElementById('pf-key-form');
if (keyForm) {
  const opener = document.getElementById('pf-key-open');
  const fresh = document.getElementById('pf-new-key');
  const open = (isOpen) => {
    keyForm.hidden = !isOpen;
    opener.textContent = isOpen ? opener.dataset.close : opener.dataset.open;
    opener.classList.toggle('btn-primary', !isOpen);
    opener.classList.toggle('btn-ghost', isOpen);
  };
  opener.addEventListener('click', () => {
    fresh.hidden = true;
    open(keyForm.hidden);
  });
  keyForm.addEventListener('submit', (event) => {
    if (keyForm.querySelector('[name="permissions"]:checked')) return;
    event.preventDefault();
    event.stopPropagation();
    notices.error(keyForm.dataset.needsRight);
  }, true);
  keyForm.addEventListener('kotbo:written', ({ detail }) => {
    const key = detail.answer?.fullKey;
    if (!key) return;
    document.getElementById('pf-new-key-value').textContent = key;
    fresh.hidden = false;
    keyForm.reset();
    open(false);
  });
}
