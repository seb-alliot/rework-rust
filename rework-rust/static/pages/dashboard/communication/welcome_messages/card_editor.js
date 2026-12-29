// The editor of a card (`components/welcome/card_editor.html`): its elements are moved and
// sized on the preview itself. The drawing is kept in JSON in a field of the form, which
// saves it with the message; an empty field is the usual card.
//   [data-set="size"]    a field that changes the element picked
//   [data-whole="glow"]  one that changes the whole card
import { contrast } from '../../../../shared/look/contrast.js';
import { HEIGHT, WIDTH, designIn, paintCard, paletteOf, usualDesign } from './card_drawing.js';

const MOST = 20;
/** How near its middle an element is drawn to it. */
const MAGNET = 8;

const editorOf = (form) => form?.querySelector('.card-editor');
const clamp = (value, least, most) => Math.round(Math.min(most, Math.max(least, value)));
const field = (editor) => editor.closest('form').elements[editor.dataset.kept];
const design = (editor) => designIn(editor.closest('form'));
const pickedIn = (editor) => design(editor).elements.find(({ id }) => id === editor.dataset.picked);

/** `next`: null for the usual card. The scripts of the form follow the field. */
function keep(editor, next) {
  const kept = field(editor);
  kept.value = next ? JSON.stringify(next) : '';
  kept.dispatchEvent(new Event('input', { bubbles: true }));
}

function change(editor, id, changes) {
  const drawn = design(editor);
  keep(editor, { ...drawn, elements: drawn.elements.map((element) => (element.id === id ? { ...element, ...changes } : element)) });
}

function nameOf({ type, text }, editor) {
  const { avatar, shape, text: usual } = editor.dataset;
  if (type === 'avatar') return avatar;
  return type === 'rect' ? shape : text || usual;
}

/** Where `element` is on the card, in percents. The width of a text is a guess. */
function boxOf(element) {
  const { type, x, y, size } = element;
  let [width, height] = [size, size];
  if (type === 'rect') ({ width, height } = element);
  if (type === 'text') [width, height] = [Math.min(WIDTH, Math.max(3, element.text.length) * size * 0.7), size * 1.2];
  const top = type === 'text' ? y - size : y - height / 2;
  const share = (part, whole) => `${(part / whole) * 100}%`;
  return { left: share(x - width / 2, WIDTH), top: share(top, HEIGHT), width: share(width, WIDTH), height: share(height, HEIGHT) };
}

/** One child of `list` by element, copied from its template. Those there stay: one may be
 * held by the pointer. */
function childrenFor(list, elements) {
  const there = new Map([...list.querySelectorAll('[data-element]')].map((child) => [child.dataset.element, child]));
  const children = elements.map(({ id }) => {
    const child = there.get(id) ?? list.querySelector('template').content.firstElementChild.cloneNode(true);
    child.dataset.element = id;
    return child;
  });
  for (const child of there.values()) if (!children.includes(child)) child.remove();
  children.forEach((child, at) => {
    const place = list.querySelectorAll('[data-element]')[at];
    if (place !== child) list.insertBefore(child, place ?? null);
  });
  return children;
}

function show(control, value) {
  if (control.type === 'checkbox') control.checked = value;
  else {
    const shown = control.type === 'color' ? value.slice(0, 7) : String(value);
    if (control.value !== shown) control.value = shown;
  }
  const said = control.closest('label').querySelector('[data-value]');
  if (said) said.textContent = String(value);
}

function isHardToRead({ background, elements }) {
  const texts = elements.filter(({ type }) => type === 'text');
  return texts.some(({ color }) => Object.values(background).some((behind) => contrast(color.slice(0, 7), behind.slice(0, 7)) < 3));
}

function draw(editor) {
  const form = editor.closest('form');
  const drawn = design(editor);
  const { elements } = drawn;
  const picked = elements.find(({ id }) => id === editor.dataset.picked);
  paintCard(editor.querySelector('canvas'), form);
  childrenFor(editor.querySelector('[data-stage]'), elements).forEach((box, at) => {
    Object.assign(box.style, boxOf(elements[at]));
    box.setAttribute('aria-label', nameOf(elements[at], editor));
    box.setAttribute('aria-pressed', String(elements[at].id === picked?.id));
  });
  childrenFor(editor.querySelector('[data-names]'), elements).forEach((item, at) => {
    const button = item.querySelector('button');
    button.textContent = nameOf(elements[at], editor);
    button.setAttribute('aria-pressed', String(elements[at].id === picked?.id));
  });
  for (const panel of editor.querySelectorAll('[data-for]')) {
    panel.hidden = panel.dataset.for !== picked?.type;
    if (!panel.hidden) for (const control of panel.querySelectorAll('[data-set]')) show(control, picked[control.dataset.set]);
  }
  const about = editor.querySelector('[data-picked-element]');
  about.hidden = !picked;
  if (picked) about.querySelector('[data-name]').textContent = nameOf(picked, editor);
  for (const control of editor.querySelectorAll('[data-whole]')) {
    const { whole } = control.dataset;
    show(control, drawn.background[whole] ?? drawn[whole]);
  }
  for (const adds of editor.querySelectorAll('[data-adds-element]')) {
    if (adds.dataset.addsElement === 'avatar') adds.hidden = elements.some(({ type }) => type === 'avatar');
    adds.disabled = elements.length >= MOST;
  }
  editor.querySelector('[data-resets]').disabled = !field(editor).value;
  editor.querySelector('[data-low-contrast]').hidden = !isHardToRead(drawn);
}

function pick(editor, id) {
  if (editor.dataset.picked === id) return;
  editor.dataset.picked = id;
  draw(editor);
}

function add(editor, type) {
  const drawn = design(editor);
  const id = type === 'avatar' ? type : `${type}-${Math.random().toString(36).slice(2, 8)}`;
  editor.dataset.picked = id;
  if (type === 'avatar') {
    // Behind the others, where the usual one is.
    keep(editor, { ...drawn, elements: [usualDesign().elements[0], ...drawn.elements] });
    return;
  }
  const added = type === 'text'
    ? { id, type, x: 400, y: 150, size: 24, color: '#ffffff', bold: false, upper: false, text: editor.dataset.newText }
    : { id, type, x: 400, y: 250, width: 200, height: 4, radius: 2, color: '#5865f2' };
  keep(editor, { ...drawn, elements: [...drawn.elements, added] });
}

function remove(editor, id) {
  const drawn = design(editor);
  keep(editor, { ...drawn, elements: drawn.elements.filter((element) => element.id !== id) });
}

/** The last one is painted over the others: one step back goes behind. */
function reorder(editor, id, step) {
  const drawn = design(editor);
  const elements = [...drawn.elements];
  const from = elements.findIndex((element) => element.id === id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= elements.length) return;
  [elements[from], elements[to]] = [elements[to], elements[from]];
  keep(editor, { ...drawn, elements });
}

const move = (editor, { id }, x, y) => change(editor, id, { x: clamp(x, 0, WIDTH), y: clamp(y, 0, HEIGHT) });

function resize(editor, { id, type, size, width, height }, right, down) {
  if (type === 'avatar') change(editor, id, { size: clamp(size + right * 2, 24, HEIGHT) });
  else if (type === 'text') change(editor, id, { size: clamp(size + down, 8, 96) });
  else change(editor, id, { width: clamp(width + right * 2, 1, WIDTH), height: clamp(height + down * 2, 1, HEIGHT) });
}

/** A color field knows no transparency: the one there stays, or a light one. */
const withTransparency = (color, before) => color + (before.slice(7) === '00' ? '40' : before.slice(7));

function changeWhole(editor, { dataset: { whole }, value }) {
  const drawn = design(editor);
  if (whole in drawn.background) keep(editor, { ...drawn, background: { ...drawn.background, [whole]: value } });
  else keep(editor, { ...drawn, [whole]: whole === 'imageOpacity' ? Number(value) : withTransparency(value, drawn[whole]) });
}

document.addEventListener('input', ({ target }) => {
  const editor = target.closest('.card-editor') ?? editorOf(target.closest('form'));
  if (!editor) return;
  if (target.matches('[data-whole]')) changeWhole(editor, target);
  else if (target.matches('[data-set]')) {
    const { checked, dataset, type, value } = target;
    change(editor, editor.dataset.picked, { [dataset.set]: type === 'checkbox' ? checked : type === 'range' ? Number(value) : value });
  } else draw(editor);
});

// What is moved: the element as it was taken, and from where.
let held = null;

document.addEventListener('pointerdown', (event) => {
  const box = event.target.closest('.card-editor__box');
  if (!box) return;
  event.preventDefault();
  box.setPointerCapture(event.pointerId);
  const editor = box.closest('.card-editor');
  pick(editor, box.dataset.element);
  held = {
    editor,
    element: pickedIn(editor),
    isSized: event.target.matches('.card-editor__corner'),
    from: [event.clientX, event.clientY],
    scale: box.parentElement.getBoundingClientRect().width / WIDTH,
  };
});
document.addEventListener('pointermove', (event) => {
  if (!held) return;
  const { editor, element, from, isSized, scale } = held;
  const [right, down] = [(event.clientX - from[0]) / scale, (event.clientY - from[1]) / scale];
  if (isSized) {
    resize(editor, element, right, down);
    return;
  }
  const x = element.x + right;
  move(editor, element, Math.abs(x - WIDTH / 2) < MAGNET ? WIDTH / 2 : x, element.y + down);
});
for (const type of ['pointerup', 'pointercancel']) document.addEventListener(type, () => { held = null; });

const STEPS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

document.addEventListener('keydown', (event) => {
  const { key, shiftKey, target } = event;
  const editor = target.closest?.('.card-editor');
  if (!editor) return;
  // The page is saved from its own button.
  if (key === 'Enter' && target.matches('input')) event.preventDefault();
  const box = target.closest('.card-editor__box');
  if (!box || !(key in STEPS || key === 'Delete')) return;
  event.preventDefault();
  if (key === 'Delete') {
    remove(editor, box.dataset.element);
    return;
  }
  const element = design(editor).elements.find(({ id }) => id === box.dataset.element);
  const [right, down] = STEPS[key].map((step) => step * (shiftKey ? 10 : 1));
  move(editor, element, element.x + right, element.y + down);
});

document.addEventListener('focusin', ({ target }) => {
  const box = target.closest('.card-editor__box');
  if (box) pick(box.closest('.card-editor'), box.dataset.element);
});

document.addEventListener('click', ({ target }) => {
  const button = target.closest('.card-editor button');
  if (!button) return;
  const editor = button.closest('.card-editor');
  const { addsElement, steps, theme } = button.dataset;
  if (addsElement) add(editor, addsElement);
  else if (steps) reorder(editor, editor.dataset.picked, Number(steps));
  else if (theme) keep(editor, usualDesign(paletteOf(theme)));
  else if (button.matches('[data-resets]')) keep(editor, null);
  else if (button.matches('[data-removes-element]')) remove(editor, editor.dataset.picked);
  else if (button.closest('[data-names]')) pick(editor, button.closest('[data-element]').dataset.element);
});

const drawIn = (within) => within.querySelectorAll('.card-editor').forEach(draw);
document.addEventListener('kotbo:added', ({ target }) => drawIn(target));
drawIn(document);
