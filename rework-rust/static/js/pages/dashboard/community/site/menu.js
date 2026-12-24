// The menu of the site, as `SiteNavigationEditor.svelte`: entries leading to a page, a
// section or an address, with one level under them. The server draws those that are
// added; this moves and removes them, and shows what the limits allow.
const formOf = (target) => target.closest?.('[data-menu]');
const entriesOf = (form) => form.querySelector('.st-menu__entries');
const edited = (form) => form.dispatchEvent(new Event('change', { bubbles: true }));

/** Shows what the limits allow, and whether the menu is empty. */
function showState(form) {
  const entries = entriesOf(form).children;
  const isFull = entries.length >= Number(form.dataset.most);
  form.querySelector('[data-menu-empty]').hidden = entries.length > 0;
  for (const button of form.querySelectorAll('[data-adds-entry]')) {
    button.disabled = isFull;
    button.title = isFull ? form.dataset.full : '';
  }
  for (const entry of entries) {
    entry.querySelector('[data-adds-under]').hidden = entry.querySelector('.st-menu__under').children.length >= Number(form.dataset.mostUnder);
  }
}

/** Shows the field of the kind picked, the only one sent, which starts anew. */
function showTarget(row, kind) {
  for (const target of row.querySelectorAll('[data-for]')) {
    target.hidden = target.dataset.for !== kind;
    if (!('disabled' in target)) continue;
    target.disabled = target.hidden;
    if (target.hidden) continue;
    if (kind === 'url') target.value = 'https://';
    // A page that is gone can't be picked again.
    else target.selectedIndex = target.options[0]?.matches('[data-gone]') ? 1 : 0;
  }
}

function move(entry, isForward) {
  const other = isForward ? entry.nextElementSibling : entry.previousElementSibling;
  if (!other) return false;
  if (isForward) other.after(entry);
  else other.before(entry);
  return true;
}

document.addEventListener('click', ({ target }) => {
  const form = formOf(target);
  const entry = form && target.closest('[data-entry]');
  if (!entry) return;
  const moves = target.closest('[data-moves]');
  if (moves) {
    if (!move(entry, moves.dataset.moves === '1')) return;
  } else if (target.closest('[data-removes]')) entry.remove();
  else return;
  showState(form);
  edited(form);
});

document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-menu] [data-kind]')) showTarget(target.closest('.st-menu__row'), target.value);
});

// Where the server added an entry.
document.addEventListener('kotbo:added', ({ target }) => {
  if (!target.matches?.('[data-menu] :is(.st-menu__entries, .st-menu__under)')) return;
  showState(formOf(target));
  edited(formOf(target));
});

const showAll = () => document.querySelectorAll('[data-menu]').forEach(showState);
document.addEventListener('kotbo:replaced', showAll);
showAll();
