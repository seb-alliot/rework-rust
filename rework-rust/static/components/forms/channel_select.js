// `components/forms/channel_select.html`: a menu with a search over its native list,
// which stays what the form sends. The menu is a `popover`: neither a dialog nor a card
// that hides what overflows cuts it. The arrows, Home, End and Enter move and pick;
// Escape closes the menu alone.
import { labeled } from 'kotbo/labeled';

const NARROWEST = 320;
const TALLEST = 352;
const ROOM = 260;
const APART = 6;
const EDGE = 8;
const started = new WeakSet();

const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

function made(tag, className, attributes = {}, text = '') {
  const element = Object.assign(document.createElement(tag), { className, textContent: text });
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  return element;
}

/** Puts the menu over a list. Answers what draws the picked channels again. */
export function start(select) {
  if (started.has(select)) return null;
  started.add(select);
  const box = select.closest('.channel-select');
  const said = select.dataset;
  const { id, multiple } = select;
  const label = select.getAttribute('aria-label');
  const icon = (name) => box.querySelector('template').content.querySelector(`[data-icon="${name}"] > svg`).cloneNode(true);

  const button = made('button', multiple ? 'channel-select__chip channel-select__chip--add' : 'channel-select__button', {
    type: 'button', 'aria-haspopup': 'listbox', 'aria-expanded': 'false',
  });
  const shown = made('span', '');
  if (multiple) {
    shown.textContent = said.add;
    button.setAttribute('aria-label', label);
    button.append(icon('plus'), shown);
  } else button.append(shown, icon('chevron-down'));
  if (select.hasAttribute('aria-describedby')) button.setAttribute('aria-describedby', select.getAttribute('aria-describedby'));

  const menu = made('div', 'channel-select__menu', { popover: 'manual', role: 'presentation' });
  const search = made('div', 'channel-select__search');
  const input = made('input', '', {
    type: 'text', role: 'combobox', autocomplete: 'off', spellcheck: 'false', placeholder: said.search,
    'aria-label': said.search, 'aria-autocomplete': 'list', 'aria-expanded': 'true', 'aria-controls': `${id}-list`,
    'data-unsent': '',
  });
  const list = made('div', 'channel-select__list', { id: `${id}-list`, role: 'listbox', 'aria-label': label });
  if (multiple) list.setAttribute('aria-multiselectable', 'true');
  search.append(icon('search'), input);
  menu.append(search, list);

  let rows = [];
  let active = 0;
  const isOpen = () => menu.matches(':popover-open');
  const changed = () => {
    select.dispatchEvent(new Event('input', { bubbles: true }));
    select.dispatchEvent(new Event('change', { bubbles: true }));
  };

  function showPicked() {
    button.disabled = select.disabled;
    if (!multiple) {
      const option = select.value ? select.selectedOptions[0] : null;
      const text = option?.text || said.placeholder || said.notPicked;
      shown.textContent = text;
      button.classList.toggle('is-empty', !option);
      button.setAttribute('aria-label', labeled(label, text));
      return;
    }
    for (const chip of box.querySelectorAll('[data-chip]')) chip.remove();
    button.before(...[...select.selectedOptions].map((option) => {
      const name = option.text || said.unknown;
      const remove = said.remove.replace('{channel}', () => name);
      const chip = made('button', 'channel-select__chip', { type: 'button', title: remove, 'aria-label': remove, 'data-chip': option.value });
      chip.disabled = select.disabled;
      chip.append(made('span', '', {}, name), icon('x'));
      return chip;
    }));
  }

  function rowOf(option, isEmpty = false) {
    const row = made('button', `channel-select__option${isEmpty ? ' channel-select__option--empty' : ''}`, {
      type: 'button', role: 'option', tabindex: '-1', id: `${id}-option-${rows.length}`,
      'aria-selected': String(!multiple && option.value === select.value),
    });
    if (option.disabled) row.setAttribute('aria-disabled', 'true');
    if (!isEmpty) row.append(made('i', '', { 'aria-hidden': 'true' }, option.dataset.glyph));
    row.append(made('b', '', {}, isEmpty ? said.emptyLabel : option.dataset.name));
    const hint = isEmpty ? said.emptyHint : option.dataset.hint;
    if (hint) row.append(made('small', '', {}, hint));
    rows.push({ row, option });
    return row;
  }

  function draw() {
    const asked = plain(input.value.trim());
    rows = [];
    const content = [];
    if (!multiple && said.emptyLabel && !asked) {
      content.push(rowOf(select.options[0], true), made('div', 'channel-select__line', { role: 'separator' }));
    }
    for (const group of select.querySelectorAll('optgroup')) {
      const options = [...group.children].filter((option) => !(multiple && option.selected) && plain(option.dataset.name).includes(asked));
      if (!options.length) continue;
      const part = made('div', '', { role: 'group' });
      if (group.label) {
        part.setAttribute('aria-label', group.label);
        part.append(made('div', 'channel-select__group', { 'aria-hidden': 'true' }, group.label));
      }
      part.append(...options.map((option) => rowOf(option)));
      content.push(part);
    }
    if (!rows.length) content.push(made('p', 'channel-select__none', { role: 'status' }, said.noResult));
    list.replaceChildren(...content);
  }

  function activate(at) {
    active = at;
    rows.forEach(({ row }, index) => row.classList.toggle('is-active', index === at));
    const row = rows[at]?.row;
    if (!row) return input.removeAttribute('aria-activedescendant');
    input.setAttribute('aria-activedescendant', row.id);
    row.scrollIntoView({ block: 'nearest' });
  }

  /** Under the button, or above it for want of room; always within the window. */
  function place() {
    const from = button.getBoundingClientRect();
    const width = Math.min(Math.max(from.width, NARROWEST), innerWidth - 2 * EDGE);
    const below = innerHeight - from.bottom - APART - EDGE;
    const above = from.top - APART - EDGE;
    const isAbove = below < ROOM && above > below;
    Object.assign(menu.style, {
      width: `${width}px`,
      left: `${Math.max(EDGE, Math.min(from.right - width, innerWidth - width - EDGE))}px`,
      top: isAbove ? 'auto' : `${from.bottom + APART}px`,
      bottom: isAbove ? `${innerHeight - from.top + APART}px` : 'auto',
      maxHeight: `${Math.max(160, Math.min(TALLEST, isAbove ? above : below))}px`,
    });
  }

  const outside = ({ target }) => !box.contains(target) && close();
  function open() {
    if (select.disabled || isOpen()) return;
    input.value = '';
    draw();
    menu.showPopover();
    place();
    button.setAttribute('aria-expanded', 'true');
    button.setAttribute('aria-controls', list.id);
    input.focus();
    activate(Math.max(0, multiple ? 0 : rows.findIndex(({ option }) => option.value === select.value)));
    addEventListener('scroll', place, true);
    addEventListener('resize', place);
    addEventListener('pointerdown', outside);
  }
  function close(isBack = false) {
    if (!isOpen()) return;
    menu.hidePopover();
    button.setAttribute('aria-expanded', 'false');
    button.removeAttribute('aria-controls');
    removeEventListener('scroll', place, true);
    removeEventListener('resize', place);
    removeEventListener('pointerdown', outside);
    if (isBack) button.focus();
  }

  function pick(option) {
    if (!option || option.disabled) return;
    const isSame = option.selected;
    option.selected = true;
    close(true);
    if (isSame) return;
    showPicked();
    changed();
  }

  button.addEventListener('click', () => (isOpen() ? close() : open()));
  button.addEventListener('keydown', (event) => {
    if (!['ArrowDown', 'ArrowUp'].includes(event.key)) return;
    event.preventDefault();
    open();
  });
  box.addEventListener('click', ({ target }) => {
    const chip = target.closest('[data-chip]');
    if (!chip) return;
    for (const option of select.selectedOptions) if (option.value === chip.dataset.chip) option.selected = false;
    showPicked();
    changed();
  });
  list.addEventListener('pointerdown', (event) => event.preventDefault());
  list.addEventListener('click', ({ target }) => pick(rows.find(({ row }) => row === target.closest('[role="option"]'))?.option));
  input.addEventListener('input', () => { draw(); activate(0); });
  input.addEventListener('keydown', (event) => {
    const count = rows.length;
    const to = {
      ArrowDown: (active + 1) % count, ArrowUp: (active - 1 + count) % count, Home: 0, End: count - 1,
    }[event.key];
    if (to !== undefined) {
      event.preventDefault();
      if (count) activate(to);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      pick(rows[active]?.option);
    } else if (event.key === 'Escape') {
      // The menu only, not the dialog around it.
      event.preventDefault();
      event.stopPropagation();
      close(true);
    } else if (event.key === 'Tab') close();
  });

  // Another script may pick too, or empty the form.
  select.addEventListener('change', showPicked);
  select.form?.addEventListener('reset', () => setTimeout(showPicked));
  // Hidden, a required list would hold the form back without a word.
  select.required = false;
  // The label of the page now leads to the button.
  select.id = `${id}-value`;
  select.hidden = true;
  button.id = id;
  box.append(button, menu);
  showPicked();
  return showPicked;
}

const startAll = (within) => within.querySelectorAll('select[data-channel-select]').forEach(start);
startAll(document);
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
