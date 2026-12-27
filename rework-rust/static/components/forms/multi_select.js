import { asChannels } from 'kotbo/server-channels';

const normalize = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();

function node(tag, className, attributes = {}) {
  const element = Object.assign(document.createElement(tag), { className });
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  return element;
}

/** What a select says: its own words, else those of the page. */
const said = (own, common) => own || document.body.dataset[common] || '';

function enhance(select) {
  const { id } = select;
  let options = [...select.options];
  const wrapper = node('div', 'multi-select__box');
  const input = node('input', 'multi-select__input', {
    id,
    type: 'text',
    role: 'combobox',
    autocomplete: 'off',
    'aria-autocomplete': 'list',
    'aria-expanded': 'false',
    'aria-controls': `${id}-list`,
  });
  const list = node('ul', 'multi-select__list', {
    id: `${id}-list`,
    role: 'listbox',
    'aria-multiselectable': 'true',
  });
  for (const name of ['aria-describedby', 'aria-invalid', 'aria-label']) {
    if (select.hasAttribute(name)) input.setAttribute(name, select.getAttribute(name));
  }
  list.hidden = true;
  let shown = [];
  let active = -1;
  // What an option is searched by, worked out once: a server has thousands of them.
  const searched = new WeakMap();
  const wordsOf = (option) => {
    if (!searched.has(option)) searched.set(option, normalize(option.text));
    return searched.get(option);
  };

  const dispatch = (type) => select.dispatchEvent(new Event(type, { bubbles: true }));
  const selected = () => options.filter((option) => option.selected);
  const accent = ['success', 'danger', 'error'].includes(select.dataset.accent)
    ? (select.dataset.accent === 'error' ? 'danger' : select.dataset.accent)
    : 'primary';

  // `data-most`: how many at most, `data-full` being what to say then.
  const most = Number(select.dataset.most ?? Infinity);
  const isFull = () => selected().length >= most;
  // Hidden, a required list would hold the form back without a word: the search
  // is required instead, while nothing is picked.
  const isRequired = select.required;
  select.required = false;

  function drawPills() {
    input.disabled = select.disabled || isFull();
    input.required = isRequired && !selected().length;
    input.placeholder = isFull() ? select.dataset.full : select.dataset.placeholder || '';
    for (const pill of wrapper.querySelectorAll('.multi-select__pill')) pill.remove();
    for (const option of selected()) {
      const pill = node('span', `multi-select__pill multi-select__pill--${accent}`);
      const label = node('span', '');
      label.textContent = option.text;
      pill.append(label);
      if (!select.disabled) {
        const remove = node('button', 'multi-select__remove', {
          type: 'button',
          'aria-label': `${said(select.dataset.removeLabel, 'selectRemove')} ${option.text}`,
          title: `${said(select.dataset.removeLabel, 'selectRemove')} ${option.text}`,
        });
        remove.textContent = '×';
        remove.addEventListener('mousedown', (event) => event.preventDefault());
        remove.addEventListener('click', () => {
          option.selected = false;
          dispatch('input');
          dispatch('change');
          drawPills();
          input.focus();
          show(input.value);
        });
        pill.append(remove);
      }
      wrapper.insertBefore(pill, input);
    }
  }

  function show(query) {
    const [asked, id] = [normalize(query), query.trim()];
    shown = options.filter((option) => !option.selected && (wordsOf(option).includes(asked) || option.value.includes(id)));
    list.replaceChildren(...shown.map((option, index) => {
      const row = node('li', 'multi-select__option', {
        id: `${id}-option-${index}`,
        role: 'option',
        'aria-selected': 'false',
        'data-option-index': String(index),
      });
      const label = node('span', '');
      label.textContent = option.text;
      row.append(label);
      const detail = node('span', 'multi-select__option-id');
      detail.textContent = `${option.value.slice(0, 8)}…`;
      row.append(detail);
      return row;
    }));
    if (!shown.length) {
      const empty = node('li', 'multi-select__empty');
      empty.setAttribute('role', 'status');
      empty.textContent = query.trim()
        ? said(select.dataset.noResults, 'selectNoResult')
        : said(select.dataset.allSelected, 'selectAllSelected');
      list.append(empty);
    }
    // The list may be shorter than the one before.
    active = Math.min(Math.max(0, active), shown.length - 1);
    list.hidden = false;
    input.setAttribute('aria-expanded', 'true');
    activate(active);
  }

  function activate(index) {
    active = index;
    for (const [at, row] of [...list.querySelectorAll('[data-option-index]')].entries()) {
      row.classList.toggle('multi-select__option--active', at === index);
    }
    if (index < 0 || index >= shown.length) {
      input.removeAttribute('aria-activedescendant');
      return;
    }
    input.setAttribute('aria-activedescendant', `${id}-option-${index}`);
    list.querySelector(`[data-option-index="${index}"]`)?.scrollIntoView({ block: 'nearest' });
  }

  function hide() {
    list.hidden = true;
    input.setAttribute('aria-expanded', 'false');
    input.removeAttribute('aria-activedescendant');
  }

  function toggle(option) {
    if (!option || select.disabled || isFull()) return;
    option.selected = true;
    dispatch('input');
    dispatch('change');
    input.value = '';
    drawPills();
    if (isFull()) return hide();
    show('');
    input.focus();
  }

  input.addEventListener('focus', () => show(input.value));
  input.addEventListener('input', () => show(input.value));
  // A click in the list doesn't take the focus away: nothing to wait for.
  input.addEventListener('blur', hide);
  input.addEventListener('keydown', (event) => {
    if (event.key === 'Backspace' && !input.value && selected().length) {
      selected().at(-1).selected = false;
      dispatch('input');
      dispatch('change');
      drawPills();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (list.hidden) show(input.value);
      else if (shown.length) activate((active + (event.key === 'ArrowDown' ? 1 : -1) + shown.length) % shown.length);
    } else if (event.key === 'Enter' && !list.hidden) {
      event.preventDefault();
      toggle(shown[active]);
    } else if (event.key === 'Escape') {
      hide();
    }
  });
  list.addEventListener('mousedown', (event) => {
    event.preventDefault();
    const option = event.target.closest('[data-option-index]');
    if (option) toggle(shown[Number(option.dataset.optionIndex)]);
  });
  wrapper.addEventListener('click', (event) => {
    if (!event.target.closest('button')) input.focus();
  });
  select.addEventListener('change', () => {
    // A script may have changed what is offered.
    options = [...select.options];
    drawPills();
  });

  select.id = `${id}-values`;
  select.hidden = true;
  wrapper.classList.toggle('multi-select__box--disabled', select.disabled);
  select.before(wrapper);
  wrapper.append(input, list, select);
  drawPills();
}

// A list of the server's channels has a menu of its own.
const start = (select) => asChannels(select, enhance);
document.querySelectorAll('select[data-multi-select]').forEach(start);
// A row added by `repeated_rows.js`.
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll('select[data-multi-select]').forEach(start));
