// Building the editor's elements from its scripts. A `style` is always set by
// `setProperty`: the page's policy refuses the attribute.
import { siteIconSvg } from 'kotbo/site';

let fieldCount = 0;

/**
 * An element: `class`, attributes, properties (`value`, `checked`, `disabled`,
 * `hidden`…) and listeners (`onclick`…), then what it holds.
 */
export function h(tag, props = {}, ...children) {
  const element = document.createElement(tag);
  const later = [];
  for (const [name, value] of Object.entries(props ?? {})) {
    if (value === false || value === null || value === undefined) continue;
    if (name === 'class') element.className = value;
    else if (name === 'style') for (const [property, set] of Object.entries(value)) element.style.setProperty(property, String(set));
    else if (name.startsWith('on')) element.addEventListener(name.slice(2), value);
    // A select only takes its value once its options are in.
    else if (name === 'value') later.push(() => (element.value = value));
    else if (['checked', 'disabled', 'hidden', 'type', 'title', 'textContent', 'src', 'alt', 'multiple', 'readOnly', 'draggable', 'inert'].includes(name)) element[name] = value;
    else element.setAttribute(name, value === true ? '' : value);
  }
  element.append(...children.flat(Infinity).filter((child) => child !== null && child !== undefined && child !== false));
  for (const set of later) set();
  return element;
}

/** What a `<template>` the server drew holds, once more. */
export const cloned = (template) => template.content.firstElementChild.cloneNode(true);

/** An icon of the set shared with the published site: fixed paths, no typed data. */
export function icon(name, size = 18) {
  const holder = h('span', { class: 'site-icon', 'aria-hidden': 'true' });
  holder.innerHTML = siteIconSvg(name, size);
  return holder;
}

/** A button of the dashboard, `label` only read out when `iconOnly`. */
export function button(label, { variant = 'secondary', glyph, iconOnly = false, type = 'button', ...props } = {}) {
  return h('button', { class: `btn btn-${variant} btn-sm${iconOnly ? ' btn-icon' : ''}`, type, 'aria-label': iconOnly ? label : null, ...props }, glyph && icon(glyph, 15), !iconOnly && label);
}

/**
 * A label, its control and its hint. `control(id, describedBy)` builds the
 * control; a group of buttons takes no id and names itself.
 */
export function field(label, control, { hint = '', required = false } = {}) {
  fieldCount += 1;
  const id = `spe-field-${fieldCount}`;
  const help = hint ? `${id}-help` : null;
  return h('div', { class: 'field' },
    h('label', { class: 'field__label', for: id }, label, required && h('span', { class: 'field__required', 'aria-hidden': 'true' }, ' *')),
    control(id, help),
    hint && h('p', { class: 'field__hint', id: help }, hint));
}

/** One choice among a few, as `FilterPills`. */
export function pills(label, value, options, onPick, describedBy) {
  return h('div', { class: 'spe-pills', role: 'group', 'aria-label': label, 'aria-describedby': describedBy },
    options.map((option) => h('button', { class: 'spe-pill-choice', type: 'button', 'aria-pressed': String(option.value === value), onclick: () => onPick(option.value) }, option.label)));
}

/** A checkbox with its label. */
export function check(label, checked, onChange) {
  return h('label', { class: 'spe-check' }, h('input', { type: 'checkbox', checked, onchange: ({ currentTarget }) => onChange(currentTarget.checked) }), label);
}

/** Without accents, in lowercase: what a search compares. */
export const folded = (value) => value.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

/** The line under the title of a `modal`, made when the window came without one. */
export function describe(dialog, text) {
  const titles = dialog.querySelector('.modal__titles');
  const line = titles.querySelector('.modal__description') ?? titles.appendChild(h('p', { class: 'modal__description' }));
  line.textContent = text;
  line.hidden = !text;
}
