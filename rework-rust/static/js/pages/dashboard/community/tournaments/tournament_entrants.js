// The entrants of a tournament: the names pasted, and what changes one of
// them, in its row. Their order is that of `ordered_rows.js`.
const LONGEST_NAME = 64;

// ── The names pasted ──
document.addEventListener('input', ({ target }) => {
  const paste = target.closest('form[data-pastes]');
  if (!paste) return;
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
  const note = paste.querySelector('[data-duplicates]');
  note.hidden = !duplicates;
  note.textContent = note.dataset.duplicates.replace('{count}', duplicates);
  const submit = paste.querySelector('[data-says-count]');
  submit.disabled = !names.length;
  submit.textContent = submit.dataset.saysCount.replace('{count}', names.length);
});

// ── What changes a row ──
/** The row each form is open in, by the id of the form: one row at a time. */
const opened = new Map();
document.addEventListener('kotbo:leaves', () => { opened.clear(); });

const formOf = (id) => opened.get(id)?.form ?? document.getElementById(id);

/** Puts `form` in `row`, in the place of what its `button` stands for. */
function place(form, row, button) {
  if (form.id !== 'edit-entrant') return button.after(form);
  row.querySelector('[data-rank]').after(form);
  row.classList.add('is-edited');
}

function close(id) {
  const { form, row } = opened.get(id) ?? {};
  if (!form) return;
  opened.delete(id);
  if (id === 'edit-entrant') row.classList.remove('is-edited');
  const home = document.getElementById('entrant-forms');
  if (home && !home.querySelector(`#${id}`)) home.append(form);
  else form.remove();
}

document.addEventListener('click', ({ target }) => {
  const leaving = target.closest('[data-closes-row]');
  if (leaving) return close(leaving.form.id);
  const button = target.closest('[data-opens-row]');
  if (!button) return;
  const id = button.dataset.opensRow;
  const row = button.closest('li');
  close(id);
  const form = formOf(id);
  const submit = form.querySelector('[type="submit"]');
  submit.setAttribute('formaction', button.dataset.sentTo);
  if (id === 'add-player') submit.setAttribute('aria-label', button.getAttribute('aria-label'));
  form.querySelector('[data-member-search]')?.dispatchEvent(new Event('kotbo:clear'));
  const { name } = form.elements;
  if (name?.matches?.('input')) name.value = row.dataset.name;
  opened.set(id, { form, row });
  place(form, row, button);
});

/** The row was drawn again: what is written in it stays. */
document.addEventListener('kotbo:added', () => {
  for (const [id, { form, row }] of opened) {
    if (form.isConnected) continue;
    const fresh = document.querySelector(`li[data-id="${CSS.escape(row.dataset.id)}"]`);
    const button = fresh?.querySelector(`[data-opens-row="${id}"]`);
    if (!button) {
      close(id);
      continue;
    }
    document.getElementById(id)?.remove();
    opened.set(id, { form, row: fresh });
    place(form, fresh, button);
    window.htmx.process(form);
  }
});

/** Someone else goes before another name; the same one is no change. */
function changesIn(form) {
  const { name, userId } = form.elements;
  const { row } = opened.get(form.id);
  if (userId?.value && userId.value !== row.dataset.user) return { userId: userId.value };
  const written = name.value.trim();
  return written && written !== row.dataset.name ? { name: written } : null;
}
/** Before htmx sends it: with nothing changed, the row only closes. */
document.addEventListener('submit', (event) => {
  if (event.target.id !== 'edit-entrant' || changesIn(event.target)) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  close('edit-entrant');
}, { capture: true });
document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (target.id !== 'edit-entrant') return;
  const changes = changesIn(target);
  for (const field of ['name', 'userId']) if (!(field in changes)) delete detail.parameters[field];
});
document.addEventListener('change', ({ target }) => {
  if (target.form?.id === 'add-player' && target.name === 'userId') target.form.querySelector('[type="submit"]').disabled = !target.value;
});
/** Saved or refused, the row closes. */
document.addEventListener('htmx:beforeSwap', ({ detail }) => close(detail.requestConfig.elt.id));
document.addEventListener('htmx:sendError', ({ target }) => close(target.id));
