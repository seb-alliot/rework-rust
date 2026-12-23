// The entrants of a tournament: the names pasted, and the dialogs that change one
// of them. Their order is that of `ordered_rows.js`.
const LONGEST_NAME = 64;

// ── The names pasted ──
const paste = document.querySelector('form[data-pastes]');
paste?.querySelector('textarea').addEventListener('input', ({ target }) => {
  const known = [...document.querySelectorAll('li[data-name]')].map((row) => row.dataset.name.toLowerCase());
  const seen = new Set(known);
  const names = [];
  let duplicates = 0;
  for (const line of target.value.split('\n')) {
    const name = line.trim().slice(0, LONGEST_NAME);
    if (!name) continue;
    if (seen.has(name.toLowerCase())) duplicates += 1;
    else {
      seen.add(name.toLowerCase());
      names.push(name);
    }
  }
  paste.elements.names.value = JSON.stringify(names);
  const note = paste.querySelector('[data-duplicates]');
  note.hidden = !duplicates;
  note.textContent = note.dataset.duplicates.replace('{count}', duplicates);
  const submit = paste.querySelector('[data-says-count]');
  submit.disabled = !names.length;
  submit.textContent = submit.dataset.saysCount.replace('{count}', names.length);
});

// ── The dialogs ──
/** Before `modal.js` opens it: the dialog is about the row of its button. */
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-sent-to]');
  if (!button) return;
  const dialog = document.getElementById(button.dataset.opens);
  const form = dialog.querySelector('form');
  form.dataset.writes = button.dataset.sentTo;
  dialog.querySelector('.modal__title').textContent = button.getAttribute('aria-label');
  dialog.querySelector('[data-member-search]')?.dispatchEvent(new Event('kotbo:clear'));
  const { name } = form.elements;
  if (name?.matches?.('input')) name.value = name.defaultValue = button.closest('li').dataset.name;
}, { capture: true });

const edit = document.querySelector('#edit-entrant form');
/** A replacement brings its own name. */
edit?.addEventListener('change', ({ target }) => {
  if (target.name === 'userId') edit.elements.name.disabled = Boolean(target.value);
});
edit?.addEventListener('submit', (event) => {
  const { name, userId } = edit.elements;
  if (userId?.value || name.value.trim() !== name.defaultValue) return;
  event.preventDefault();
  event.stopPropagation();
  edit.closest('dialog').close();
});
