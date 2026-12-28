// The controls of the settings of a node, bound to what they set: `holder[name]`.
import { h } from '../dom.js';

/**
 * A select on `holder[name]`; an unset value takes the first option, as Svelte's
 * `bind:value`. `redraws()` once another is picked.
 */
export function select(holder, name, options, { id, describedBy, numeric = false, redraws = null, disabled = false } = {}) {
  const read = (value) => (numeric ? Number(value) : value);
  const element = h('select', {
    class: 'input',
    id,
    'aria-describedby': describedBy,
    disabled,
    value: holder[name] === undefined || holder[name] === null ? undefined : String(holder[name]),
    onchange: ({ currentTarget }) => {
      holder[name] = read(currentTarget.value);
      redraws?.();
    },
  }, options.map(([value, label]) => h('option', { value: String(value) }, label)));
  if (holder[name] === undefined) holder[name] = read(element.value);
  return element;
}

/** A text input on `holder[name]`. */
export function typed(holder, name, { id, describedBy, ...props } = {}) {
  return h('input', { class: 'input', id, 'aria-describedby': describedBy, value: holder[name] ?? '', oninput: ({ currentTarget }) => (holder[name] = currentTarget.value), ...props });
}

/** The same on an item of a list, written back by `set(patch)`. */
export const typedItem = (value, label, set, props = {}) => h('input', { class: 'input', 'aria-label': label, placeholder: label, value: value ?? '', oninput: ({ currentTarget }) => set(currentTarget.value), ...props });

/** `list`, `patch` written over the item at `index`. */
export const changed = (list, index, patch) => list.map((each, at) => (at === index ? { ...each, ...patch } : each));
