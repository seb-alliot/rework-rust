// The channels one by one: the settings of the one that is opened, and the search.
// The address keeps both, as the page reloads after each change.
const rows = [...document.querySelectorAll('[data-channel]')];
const filter = document.querySelector('[data-channel-filter]');
const nothing = document.querySelector('[data-no-channel]');
const settings = document.querySelector('#channel-settings');

const keep = (address) => history.replaceState(history.state, '', address);

function fill(row) {
  const { channel, name, features, also, isManageable } = row.dataset;
  const content = settings.content.cloneNode(true);
  for (const one of content.querySelectorAll('[data-writes]')) one.dataset.writes = one.dataset.writes.replace('ID', channel);
  for (const one of content.querySelectorAll('[data-confirms]')) one.dataset.confirms = one.dataset.confirms.replaceAll('{name}', name);
  const isOn = new Set(features.split(' '));
  for (const { feature, enabled } of [...content.querySelectorAll('form:not([data-rename])')].map((form) => form.elements)) enabled.checked = enabled.defaultChecked = isOn.has(feature.value);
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

for (const row of rows) {
  row.addEventListener('toggle', () => {
    if (row.open) {
      if (!row.querySelector('.channel-row__settings')) fill(row);
      for (const other of rows) if (other !== row) other.open = false;
      keep(`#${row.id}`);
    } else if (location.hash === `#${row.id}`) keep(location.pathname + location.search);
  });
}

document.addEventListener('click', ({ target }) => {
  const does = target.closest('[data-channel] [data-does]');
  if (does) rename(does.closest('[data-channel]'), does.dataset.does === 'rename');
});
document.addEventListener('keydown', ({ key, target }) => {
  if (key === 'Escape' && target.closest('[data-rename]')) rename(target.closest('[data-channel]'), false);
});

function search() {
  const asked = filter.value.trim().toLowerCase();
  for (const row of rows) row.hidden = ![row.dataset.name, row.dataset.category].some((name) => name.toLowerCase().includes(asked));
  nothing.hidden = rows.some((row) => !row.hidden);
}

filter.addEventListener('input', () => {
  search();
  keep(`${location.pathname}${filter.value ? `?q=${encodeURIComponent(filter.value)}` : ''}${location.hash}`);
});
filter.value = new URLSearchParams(location.search).get('q') ?? '';
search();

const opened = rows.find((row) => location.hash === `#${row.id}`);
if (opened) opened.open = true;
