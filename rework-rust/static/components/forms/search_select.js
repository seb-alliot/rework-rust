// Adds a search to a `<select data-search-select>`. The select stays, hidden:
// it is what the form sends, and what is shown without JavaScript. A disabled option
// isn't offered. `data-icon` on an option: the name of an icon before its text.
import { asChannels } from 'kotbo/server-channels';

const plain = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();
const CREATE = Symbol('create');

function element(tag, className, attributes = {}) {
  const made = Object.assign(document.createElement(tag), { className });
  for (const [name, value] of Object.entries(attributes)) made.setAttribute(name, value);
  return made;
}

/** The icon `name`, copied from one of the page: they are all of the same file. */
function iconOf(name) {
  const icon = document.querySelector('svg.icon')?.cloneNode(true);
  const use = icon?.querySelector('use');
  if (!use) return null;
  use.setAttribute('href', use.getAttribute('href').replace(/#.*$/, `#${name}`));
  return icon;
}

/** What a select says: its own words, else those of the page. */
const said = (own, common) => own || document.body.dataset[common] || '';

function addSearch(select) {
  const { id } = select;
  const enhanced = select.hasAttribute('data-searchable-select');
  const offered = () => [...select.options].filter((option) => option.value);
  let options = offered();
  const picked = () => select.value ? select.selectedOptions[0]?.text ?? '' : '';
  const mark = options.some((option) => option.dataset.icon) ? element('span', 'searchable-select__icon') : null;
  /** The text of what is picked, and its icon. */
  const showPicked = () => {
    input.value = picked();
    if (!mark) return;
    const name = select.value ? select.selectedOptions[0]?.dataset.icon : null;
    mark.replaceChildren(...[name && iconOf(name)].filter(Boolean));
  };
  const box = element('div', 'search-select');
  const input = element('input', 'input', {
    type: 'text', role: 'combobox', autocomplete: 'off',
    'aria-autocomplete': 'list', 'aria-expanded': 'false', 'aria-controls': `${id}-list`,
  });
  const clear = enhanced && select.hasAttribute('data-clearable')
    ? element('button', 'searchable-select__clear', {
      type: 'button', 'aria-label': said(select.dataset.clearLabel, 'selectClear'),
      title: said(select.dataset.clearLabel, 'selectClear'),
    })
    : null;
  for (const name of ['aria-describedby', 'aria-invalid']) {
    if (select.hasAttribute(name)) input.setAttribute(name, select.getAttribute(name));
  }
  if (enhanced) {
    input.placeholder = select.dataset.placeholder || '';
    input.classList.add('searchable-select__input');
    input.disabled = select.disabled;
    if (select.dataset.className) input.classList.add(...select.dataset.className.split(/\s+/).filter(Boolean));
  }
  const list = element('ul', 'search-select__list', { id: `${id}-list`, role: 'listbox' });
  let shown = [];
  let active = 0;
  let createRow;
  // What an option is searched by, worked out once: a server has thousands of them.
  const searched = new WeakMap();
  const wordsOf = (option) => {
    if (!searched.has(option)) searched.set(option, [plain(option.text), plain(option.dataset.searchId || option.value)]);
    return searched.get(option);
  };

  showPicked();
  input.disabled = select.disabled;
  list.hidden = true;

  const emitChange = () => {
    select.dispatchEvent(new Event('input', { bubbles: true }));
    select.dispatchEvent(new Event('change', { bubbles: true }));
  };

  function optionRow(option, at) {
    const row = element('li', 'search-select__option', {
      id: `${id}-option-${at}`, role: 'option', 'aria-selected': String(option.selected),
      'data-option-index': String(at),
    });
    const name = element('span', 'search-select__name');
    name.textContent = option.text;
    row.append(name);

    if (enhanced && option.dataset.color && /^#[\da-f]{3,8}$/i.test(option.dataset.color)) {
      const dot = element('span', 'search-select__dot');
      dot.style.backgroundColor = option.dataset.color;
      row.prepend(dot);
    }
    const icon = option.dataset.icon && iconOf(option.dataset.icon);
    if (icon) row.prepend(icon);
    if (enhanced && select.dataset.showId === 'true') {
      const optionId = option.dataset.searchId || option.value;
      const detail = element('span', 'search-select__id');
      detail.textContent = optionId;
      row.append(detail);
    }
    return row;
  }

  function createOption() {
    const query = input.value.trim();
    const asked = plain(query);
    const exact = options.some((option) => wordsOf(option)[0] === asked);
    if (!enhanced || !select.hasAttribute('data-create') || !query || exact) return null;
    const row = element('li', 'search-select__create', {
      id: `${id}-create`, role: 'option', 'aria-selected': 'false', 'data-create-option': '',
    });
    row.textContent = said(select.dataset.createLabel, 'selectCreate').replace('{query}', () => query);
    return row;
  }

  function show(query) {
    const asked = plain(query);
    shown = options.filter((option) => !option.disabled && wordsOf(option).some((words) => words.includes(asked)));
    const rows = shown.map(optionRow);
    if (!shown.length) {
      const empty = element('li', 'search-select__empty');
      empty.textContent = said(select.dataset.noResult, 'selectNoResult');
      rows.push(empty);
    }
    createRow = createOption();
    if (createRow) rows.push(createRow);
    list.replaceChildren(...rows);
    list.hidden = false;
    input.setAttribute('aria-expanded', 'true');
    activate(Math.max(0, shown.findIndex((option) => option.selected)));
  }

  function activate(at) {
    active = at;
    [...list.querySelectorAll('[role="option"]')].forEach((row) => {
      row.classList.toggle('search-select__option--active', Number(row.dataset.optionIndex) === at);
    });
    createRow?.classList.toggle('search-select__create--active', at === shown.length);
    if (createRow && at === shown.length) {
      input.setAttribute('aria-activedescendant', createRow.id);
      createRow.scrollIntoView({ block: 'nearest' });
      return;
    }
    if (at < 0 || at >= shown.length) {
      input.removeAttribute('aria-activedescendant');
      return;
    }
    input.setAttribute('aria-activedescendant', `${id}-option-${at}`);
    list.querySelector(`[data-option-index="${at}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  function hide() {
    list.hidden = true;
    input.setAttribute('aria-expanded', 'false');
    input.removeAttribute('aria-activedescendant');
    showPicked();
  }

  function pick(option) {
    if (option && !option.selected) {
      option.selected = true;
      emitChange();
    }
    hide();
  }

  function create() {
    const query = input.value.trim();
    const detail = {
      query,
      select,
      setLoading(loading) {
        if (createRow) createRow.setAttribute('aria-busy', String(loading));
      },
      addOption(option) {
        if (!option || typeof option.id !== 'string' || typeof option.name !== 'string') return;
        if (options.some((existing) => existing.value === option.id)) return;
        const added = new Option(option.name, option.id, true, true);
        if (typeof option.color === 'string' && /^#[\da-f]{3,8}$/i.test(option.color)) {
          added.dataset.color = option.color;
        }
        added.dataset.searchId = option.id;
        select.add(added);
        options.push(added);
        emitChange();
        hide();
      },
    };
    input.dispatchEvent(new CustomEvent('kotbo:create-option', { bubbles: true, detail }));
  }

  clear?.addEventListener('mousedown', (event) => event.preventDefault());
  clear?.addEventListener('click', () => {
    select.value = '';
    emitChange();
    input.value = '';
    input.focus();
    show('');
  });
  input.addEventListener('click', () => {
    input.select();
    show('');
  });
  input.addEventListener('input', () => show(input.value));
  input.addEventListener('blur', hide);
  input.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      if (list.hidden) show('');
      else {
        const count = shown.length + Number(Boolean(createRow));
        if (count) activate((active + step + count) % count);
      }
    } else if (event.key === 'Enter' && !list.hidden) {
      event.preventDefault();
      if (active >= 0 && active < shown.length) pick(shown[active]);
      else if (createRow && active === shown.length) create();
    } else if (event.key === 'Escape' && !list.hidden) {
      event.preventDefault();
      hide();
    }
  });
  // Before the input loses the focus, which hides the list.
  list.addEventListener('mousedown', (event) => {
    event.preventDefault();
    const row = event.target.closest('.search-select__option');
    if (row) pick(shown[Number(row.dataset.optionIndex)]);
    else if (event.target.closest('[data-create-option]')) create();
  });

  // Another script may pick too.
  select.addEventListener('change', showPicked);
  // Or offer others.
  new MutationObserver(() => {
    options = offered();
    if (list.hidden) showPicked();
  }).observe(select, { childList: true });

  // Hidden, a required list would hold the form back without a word.
  input.required = select.required;
  select.required = false;
  // The label now leads to the search.
  select.id = `${id}-value`;
  select.hidden = true;
  input.id = id;
  if (clear) clear.textContent = '×';
  select.before(box);
  if (mark) box.append(mark);
  box.append(input);
  if (clear) box.append(clear);
  box.append(list, select);
}

const SELECTS = 'select[data-search-select], select[data-searchable-select]';
// A list of the server's channels has a menu of its own.
const enhance = (select) => (select.hasAttribute('data-searchable-select') ? asChannels(select, addSearch) : addSearch(select));
document.querySelectorAll(SELECTS).forEach(enhance);
// A row added by `repeated_rows.js`.
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll(SELECTS).forEach(enhance));
