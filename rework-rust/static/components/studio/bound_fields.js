// The fields of `components/studio/drawing_fields.html`, tied to what is drawn.
//   data-path="badge.fill.a"        what the field holds; a number for a range or with
//                                   `data-is-number`, and `data-on` or `data-off` for a box
//                                   that isn't a yes or a no
//   data-written="Angle : {value}°" data-of="badge.fill.angle"
//   data-shown-when="badge.cap=round"  shown while it is so; `path` alone, while it holds
//                                   something; several, one after the other
import { showColor } from 'kotbo/color-picker';

const COLOR = /^#([0-9a-f]{3}){1,2}$/i;

const read = (state, path) => path.split('.').reduce((held, key) => held?.[key], state);

function write(state, path, value) {
  const keys = path.split('.');
  const last = keys.pop();
  keys.reduce((held, key) => held[key], state)[last] = value;
}

function valueOf(field) {
  const { on, off, isNumber } = field.dataset;
  if (field.type === 'checkbox') return on === undefined ? field.checked : field.checked ? on : off;
  return field.type === 'range' || isNumber !== undefined ? Number(field.value) : field.value;
}

function fill(field, value) {
  if (field.type === 'checkbox') field.checked = field.dataset.on === undefined ? Boolean(value) : value !== field.dataset.off;
  else if (field.type === 'radio') field.checked = field.value === value;
  else if (field.dataset.isColor !== undefined) showColor(field, value);
  // The one being written in stays as it is.
  else if (field !== document.activeElement || field.type !== 'text' || value === '') field.value = value;
}

const isSo = (state, condition) => {
  const [path, wanted] = condition.split('=');
  const value = read(state, path);
  return wanted === undefined ? Boolean(value) : wanted.split('|').includes(String(value));
};

/** Shows in `root` what `state` holds. */
export function showFields(root, state) {
  for (const part of root.querySelectorAll('[data-shown-when]')) part.hidden = !part.dataset.shownWhen.split(' ').every((condition) => isSo(state, condition));
  for (const field of root.querySelectorAll('[data-path]')) {
    const value = read(state, field.dataset.path);
    if (value !== undefined) fill(field, value);
  }
  for (const said of root.querySelectorAll('[data-written]')) said.textContent = said.dataset.written.replace('{value}', read(state, said.dataset.of) ?? '');
}

/** Writes in `state` what is changed in `root`, then calls `changed` with its path. */
export function bindFields(root, state, changed) {
  root.addEventListener('input', ({ target }) => {
    const { path, isColor } = target.dataset;
    if (!path || read(state, path) === undefined) return;
    // A code half written is no color yet.
    if (isColor !== undefined && !COLOR.test(target.value)) return;
    write(state, path, valueOf(target));
    changed(path);
  });
}
