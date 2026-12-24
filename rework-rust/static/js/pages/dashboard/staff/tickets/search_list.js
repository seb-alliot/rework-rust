// The search and the filter of a list of the tickets, applied as they are typed.
// `[data-search-list]` holds `[data-list-search]`, maybe a `[data-list-filter]`
// select (`category`: it matches the `data-category` of a row, else one of its
// `data-kinds`), the rows `[data-words]` of `[data-list]`, and `[data-list-none]`
// shown when none is left, its title written from `data-says-query` (`{q}` or
// `{query}`), else `data-says-filter`. Ctrl or Cmd + F goes to the search, Escape
// empties it, Enter opens the first row's `[data-first-action]`. A list drawn again
// keeps what was looked for.
const isMac = /Mac|iPhone|iPad/.test(navigator.platform);

const kept = { query: '', filter: '' };

function dress(box) {
  const search = box.querySelector('[data-list-search]');
  const clear = box.querySelector('[data-list-clear]');
  const key = box.querySelector('[data-list-key]');
  const filter = box.querySelector('[data-list-filter]');
  const list = box.querySelector('[data-list]');
  const none = box.querySelector('[data-list-none]');
  const rows = list ? [...list.querySelectorAll(':scope > [data-words]')] : [];
  if (key) key.textContent = isMac ? '⌘ F' : 'Ctrl F';

  const query = () => search.value.trim().toLowerCase().replace(/^@/, '');
  const matchesQuery = (row, wanted) => !wanted || row.dataset.words.includes(wanted);
  const matchesFilter = (row, value) => {
    if (!value) return true;
    if (filter.dataset.listFilter === 'category') return row.dataset.category === value;
    return row.dataset.kinds.split(' ').includes(value);
  };

  function apply() {
    kept.query = search.value;
    kept.filter = filter?.value ?? '';
    const wanted = query();
    const value = filter?.value ?? '';
    const shown = rows.filter((row) => {
      row.hidden = !(matchesQuery(row, wanted) && matchesFilter(row, value));
      return !row.hidden;
    });
    for (const option of filter?.options ?? []) {
      if (option.dataset.label === undefined) continue;
      const count = rows.filter((row) => matchesQuery(row, wanted) && matchesFilter(row, option.value)).length;
      option.textContent = `${option.dataset.label} (${count})`;
    }
    if (clear) clear.hidden = !search.value;
    if (key) key.hidden = Boolean(search.value);
    if (list) list.hidden = rows.length > 0 && shown.length === 0;
    if (!none) return;
    none.hidden = rows.length === 0 || shown.length > 0;
    const typed = search.value.trim() || (filter?.dataset.listFilter === 'category' ? value : '');
    const title = none.querySelector('.empty-state__title');
    if (title) title.textContent = typed || !none.dataset.saysFilter ? none.dataset.saysQuery.replace(/\{(q|query)\}/, typed) : none.dataset.saysFilter;
  }

  function reset() {
    search.value = '';
    if (filter) filter.value = '';
    apply();
    search.focus();
  }

  search.addEventListener('input', apply);
  filter?.addEventListener('change', apply);
  clear?.addEventListener('click', reset);
  none?.querySelector('[data-list-reset]')?.addEventListener('click', reset);
  search.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && search.value) {
      event.preventDefault();
      event.stopPropagation();
      search.value = '';
      apply();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      rows.find((row) => !row.hidden)?.querySelector('[data-first-action]')?.click();
    }
  });
  search.value = kept.query;
  if (filter) {
    filter.value = kept.filter;
    // The category of the last macro deleted is no longer there.
    if (filter.selectedIndex < 0) filter.value = '';
  }
  apply();
}

const dressAll = (within) => within.querySelectorAll('[data-search-list]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));

addEventListener('keydown', (event) => {
  const isShortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f';
  const search = document.querySelector('[data-search-list] [data-list-search]');
  if (!isShortcut || !search || document.activeElement === search || document.querySelector('dialog[open]')) return;
  event.preventDefault();
  search.focus();
  search.select();
});
