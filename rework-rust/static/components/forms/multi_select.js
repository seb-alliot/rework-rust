const normalize = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();

function node(tag, className, attributes = {}) {
  const element = Object.assign(document.createElement(tag), { className });
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  return element;
}

function enhance(select) {
  const { id } = select;
  const options = [...select.options];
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
  for (const name of ['aria-describedby', 'aria-invalid']) {
    if (select.hasAttribute(name)) input.setAttribute(name, select.getAttribute(name));
  }
  input.placeholder = select.dataset.placeholder || '';
  input.disabled = select.disabled;
  list.hidden = true;
  let shown = [];
  let active = -1;

  const dispatch = (type) => select.dispatchEvent(new Event(type, { bubbles: true }));
  const selected = () => options.filter((option) => option.selected);
  const accent = ['success', 'danger', 'error'].includes(select.dataset.accent)
    ? (select.dataset.accent === 'error' ? 'danger' : select.dataset.accent)
    : 'primary';

  function drawPills() {
    for (const pill of wrapper.querySelectorAll('.multi-select__pill')) pill.remove();
    for (const option of selected()) {
      const pill = node('span', `multi-select__pill multi-select__pill--${accent}`);
      const label = node('span', '');
      label.textContent = option.text;
      pill.append(label);
      if (!select.disabled) {
        const remove = node('button', 'multi-select__remove', {
          type: 'button',
          'aria-label': `${select.dataset.removeLabel || 'Retirer'} ${option.text}`,
          title: `${select.dataset.removeLabel || 'Retirer'} ${option.text}`,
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
    shown = options.filter((option) =>
      !option.selected &&
      (normalize(option.text).includes(normalize(query)) || option.value.includes(query.trim())),
    );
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
        ? select.dataset.noResults || 'Aucun résultat'
        : select.dataset.allSelected || 'Toutes les options sont sélectionnées';
      list.append(empty);
    }
    active = shown.length ? Math.max(0, active) : -1;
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
    if (!option || select.disabled) return;
    option.selected = true;
    dispatch('input');
    dispatch('change');
    input.value = '';
    drawPills();
    show('');
    input.focus();
  }

  input.addEventListener('focus', () => show(input.value));
  input.addEventListener('input', () => show(input.value));
  input.addEventListener('blur', () => setTimeout(hide, 150));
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
  select.addEventListener('change', drawPills);

  select.id = `${id}-values`;
  select.hidden = true;
  wrapper.classList.toggle('multi-select__box--disabled', select.disabled);
  select.before(wrapper);
  wrapper.append(input, list, select);
  drawPills();
}

document.querySelectorAll('select[data-multi-select]').forEach(enhance);
