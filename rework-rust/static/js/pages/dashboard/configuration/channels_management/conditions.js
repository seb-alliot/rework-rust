// The tree of conditions of an automatic thread, drawn from the `<template id="condition">`.
// `condition` is changed in place, as the bot reads it; `changed` is called each time.
const template = document.querySelector('#condition');
let drawn = 0;

const RULE = { kind: 'rule', type: 'has_text' };
const STARTS = {
  rule: () => ({ kind: 'rule', type: 'always' }),
  group: () => ({ kind: 'group', op: 'all', children: [{ ...RULE }] }),
};

function become(condition, content) {
  for (const key of ['kind', 'type', 'value', 'ids', 'op', 'children']) delete condition[key];
  Object.assign(condition, content);
}

function hintOf({ kind, op, type, negate }, texts) {
  if (kind === 'group') return op === 'any' ? texts.any : texts.all;
  if (type === 'always') return negate ? texts.never : texts.always;
  return type === 'matches_regex' ? texts.regex : '';
}

/** The element of `condition`, `depth` groups down. `remove`: none for the first one. */
function draw(condition, depth, most, changed, remove) {
  const element = template.content.firstElementChild.cloneNode(true);
  const part = (name) => element.querySelector(`[data-of="${name}"]`);
  const mayNest = depth < most - 1;
  const asks = (part('type').querySelector(`[value="${condition.type}"]`)?.dataset.asks) || '';
  const redraw = (focused) => {
    const fresh = draw(condition, depth, most, changed, remove);
    element.replaceWith(fresh);
    enhance(fresh);
    fresh.querySelector(`[data-of="${focused}"]`)?.focus();
    changed();
  };

  for (const one of element.querySelectorAll('[data-for]')) {
    if (!one.dataset.for.split(' ').some((kind) => kind === condition.kind || (kind === asks && asks))) one.remove();
  }
  const hint = element.querySelector('[data-hint]');
  const showHint = () => {
    hint.textContent = hintOf(condition, hint.dataset);
    hint.hidden = !hint.textContent;
  };
  showHint();

  part('kind').value = condition.kind;
  if (!mayNest && condition.kind !== 'group') part('kind').querySelector('[value="group"]').remove();
  part('kind').addEventListener('change', ({ target }) => {
    become(condition, STARTS[target.value]());
    redraw('kind');
  });
  part('negate').checked = Boolean(condition.negate);
  part('negate').addEventListener('change', ({ target }) => {
    condition.negate = target.checked;
    showHint();
    changed();
  });
  if (remove) element.querySelector('[data-does="remove"]').addEventListener('click', remove);
  else element.querySelector('[data-does="remove"]').remove();

  if (condition.kind === 'group') {
    part('op').value = condition.op;
    part('op').addEventListener('change', ({ target }) => {
      condition.op = target.value;
      showHint();
      changed();
    });
    const end = element.querySelector('.condition__children > .line');
    end.before(...condition.children.map((child, at) => draw(child, depth + 1, most, changed, () => {
      condition.children.splice(at, 1);
      redraw('kind');
    })));
    const add = (does, child) => {
      const button = end.querySelector(`[data-does="${does}"]`);
      if (does === 'add-group' && !mayNest) return button.remove();
      button.addEventListener('click', () => {
        condition.children.push(child());
        redraw('kind');
      });
    };
    add('add-rule', () => ({ ...RULE }));
    add('add-group', () => ({ kind: 'group', op: 'any', children: [{ kind: 'rule', type: 'has_link' }] }));
    return element;
  }

  part('type').value = condition.type;
  part('type').addEventListener('change', ({ target }) => {
    const asked = target.selectedOptions[0].dataset.asks;
    become(condition, {
      kind: 'rule',
      type: target.value,
      ...(asked === 'number' && { value: '10' }),
      ...(['text', 'regex'].includes(asked) && { value: '' }),
      ...(['roles', 'users'].includes(asked) && { ids: [] }),
    });
    redraw('type');
  });
  const value = part('value');
  if (value) {
    value.value = condition.value ?? '';
    if (asks !== 'number') value.placeholder = value.dataset[asks];
    value.addEventListener('input', () => {
      condition.value = value.value;
      changed();
    });
  }
  const roles = part('roles');
  if (roles) {
    drawn += 1;
    roles.id = `condition-roles-${drawn}`;
    // The list they come from is written once in the page.
    roles.dataset.multiSelect = '';
    roles.addEventListener('change', () => {
      condition.ids = [...roles.selectedOptions].map((option) => option.value);
      changed();
    });
    roles.dataset.picked = (condition.ids ?? []).join(' ');
  }
  const users = part('users');
  if (users) {
    const show = () => { users.value = (condition.ids ?? []).join(', '); };
    show();
    users.addEventListener('blur', () => {
      condition.ids = users.value.split(/[\s,;]+/).filter((id) => /^\d{17,20}$/.test(id));
      show();
      changed();
    });
  }
  return element;
}

/** Fills the lists of roles, then gives them their search. */
function enhance(element) {
  const shared = document.querySelector('template[data-options="roles"]').content;
  for (const select of element.querySelectorAll('select[data-picked]')) {
    const picked = new Set(select.dataset.picked.split(' '));
    select.append(...[...shared.children].map((option) => option.cloneNode(true)));
    for (const option of select.options) option.selected = picked.has(option.value);
    delete select.dataset.picked;
  }
  element.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
}

/** Draws `condition` in `place`, alone in it. */
export function drawCondition(place, condition, changed) {
  place.replaceChildren();
  if (!condition) return;
  place.append(draw(condition, 0, Number(place.dataset.depth), changed));
  enhance(place);
}
