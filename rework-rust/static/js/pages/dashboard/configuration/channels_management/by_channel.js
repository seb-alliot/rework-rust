// The channels one by one: the settings of the one that is opened, and the search.
// The address keeps both: the list is drawn again after each change.
const rowsOf = () => [...document.querySelectorAll('[data-channel]')];
const filterOf = () => document.querySelector('[data-channel-filter]');

const keep = (address) => history.replaceState(history.state, '', address);

function fill(row) {
  const { channel, name, features, also, isManageable } = row.dataset;
  const content = document.querySelector('#channel-settings').content.cloneNode(true);
  for (const attribute of ['action', 'hx-post', 'id']) {
    for (const one of content.querySelectorAll(`[${attribute}]`)) one.setAttribute(attribute, one.getAttribute(attribute).replace(/\bCHANNEL\b/, channel));
  }
  for (const one of content.querySelectorAll('[data-confirms]')) one.dataset.confirms = one.dataset.confirms.replaceAll('{name}', name);
  const isOn = new Set(features.split(' '));
  for (const box of content.querySelectorAll('[name="enabled"]')) box.checked = box.defaultChecked = isOn.has(box.form.elements.feature.value);
  const more = content.querySelector('[data-also]');
  more.textContent = also;
  more.hidden = !also;
  const named = content.querySelector('[data-rename] [name="name"]');
  if (named) {
    named.value = named.defaultValue = name;
    named.setAttribute('aria-label', named.getAttribute('aria-label').replace('{name}', name));
  }
  for (const button of content.querySelectorAll('[data-refused]')) {
    button.disabled = isManageable === undefined;
    if (button.disabled) button.title = button.dataset.refused;
  }
  row.append(content);
  row.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
}

function rename(row, isRenaming) {
  const form = row.querySelector('[data-rename]');
  form.hidden = !isRenaming;
  row.querySelector('.channel-row__buttons').hidden = isRenaming;
  if (isRenaming) form.elements.name.focus();
  else {
    form.reset();
    row.querySelector('[data-does="rename"]').focus();
  }
}

// It doesn't bubble.
document.addEventListener('toggle', ({ target: row }) => {
  if (!row.matches?.('[data-channel]')) return;
  if (row.open) {
    if (!row.querySelector('div.channel-row__settings')) fill(row);
    for (const other of rowsOf()) if (other !== row) other.open = false;
    keep(`#${row.id}`);
  } else if (row.isConnected && location.hash === `#${row.id}`) keep(location.pathname + location.search);
}, true);

document.addEventListener('click', ({ target }) => {
  const does = target.closest('[data-channel] [data-does]');
  if (does) rename(does.closest('[data-channel]'), does.dataset.does === 'rename');
});
document.addEventListener('keydown', ({ key, target }) => {
  if (key === 'Escape' && target.closest('[data-rename]')) rename(target.closest('[data-channel]'), false);
});

function search() {
  const asked = filterOf().value.trim().toLowerCase();
  const rows = rowsOf();
  for (const row of rows) row.hidden = ![row.dataset.name, row.dataset.category].some((name) => name.toLowerCase().includes(asked));
  document.querySelector('[data-no-channel]').hidden = rows.some((row) => !row.hidden);
}

document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-channel-filter]')) return;
  search();
  keep(`${location.pathname}${target.value ? `?q=${encodeURIComponent(target.value)}` : ''}${location.hash}`);
});

function start() {
  filterOf().value = new URLSearchParams(location.search).get('q') ?? '';
  search();
  const rows = rowsOf();
  const opened = rows.find((row) => location.hash === `#${row.id}`);
  if (opened && !rows.some((row) => row.open)) opened.open = true;
}

if (filterOf()) start();
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.querySelector('[data-channel-filter]')) start();
});
