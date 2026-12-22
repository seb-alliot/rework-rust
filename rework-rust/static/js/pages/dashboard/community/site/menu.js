// The menu of the site, as `SiteNavigationEditor.svelte`: entries leading to a
// page, a section or an address, with one level under them. The entries are
// fields of the form; this adds, moves and removes them, and gives what is sent
// the shape the bot saves.
const form = document.querySelector('[data-menu]');
const entries = form.querySelector('[data-entries]');
const most = Number(form.dataset.most);
const mostUnder = Number(form.dataset.mostUnder);

const edited = () => form.dispatchEvent(new Event('change', { bubbles: true }));

function blank(template) {
  const entry = form.querySelector(template).content.firstElementChild.cloneNode(true);
  entry.querySelector('[name="id"]').value = `nav-${Math.random().toString(36).slice(2, 10)}`;
  return entry;
}

/** Shows what the limits allow, and whether the menu is empty. */
function showState() {
  const isFull = entries.children.length >= most;
  form.querySelector('[data-menu-empty]').hidden = entries.children.length > 0;
  for (const button of form.querySelectorAll('[data-adds]')) {
    button.disabled = isFull;
    button.title = isFull ? form.dataset.full : '';
  }
  for (const entry of entries.children) {
    entry.querySelector('[data-adds-under]').hidden = entry.querySelector('[data-under]').children.length >= mostUnder;
  }
}

/** Shows the field of the kind picked, the only one sent. */
function showTarget(row) {
  const kind = row.querySelector('[name="kind"]').value;
  for (const target of row.querySelectorAll('[data-for]')) {
    target.hidden = target.dataset.for !== kind;
    if ('disabled' in target) target.disabled = target.hidden;
  }
}

form.addEventListener('click', ({ target }) => {
  const entry = target.closest('[data-item]');
  if (target.closest('[data-adds]')) entries.append(blank('[data-entry-template]'));
  else if (!entry) return;
  else if (target.closest('[data-adds-under]')) entry.querySelector('[data-under]').append(blank('[data-under-template]'));
  else if (target.closest('[data-removes]')) entry.remove();
  else if (target.closest('[data-moves]')) {
    const forward = target.closest('[data-moves]').dataset.moves === '1';
    const other = forward ? entry.nextElementSibling : entry.previousElementSibling;
    if (!other) return;
    if (forward) other.after(entry);
    else other.before(entry);
  } else return;
  showState();
  edited();
});

form.addEventListener('change', ({ target }) => {
  if (target.name !== 'kind') return;
  const row = target.closest('.st-menu__row');
  showTarget(row);
  // A new address starts as one.
  const address = row.querySelector('[name="href"]');
  if (target.value === 'url') address.value = 'https://';
});

const shaped = ({ id, label, kind, pageId, section, href, children = [] }) => ({
  id,
  label,
  target: kind === 'page' ? { type: 'page', pageId } : kind === 'section' ? { type: 'section', section } : kind === 'url' ? { type: 'url', href } : null,
  children: children.map(shaped),
});

// An entry without a label is left out.
form.addEventListener('kotbo:write', ({ detail }) => {
  detail.bodies = detail.bodies.map(({ navigation = [] }) => ({ navigation: navigation.filter(({ label }) => label.trim()).map(shaped) }));
});

showState();
