// The `+ Add` panel, as `AddPanel.svelte`: the ready-made sections (schematic
// thumbnails, by category) and the elements to put in the current column (the
// same as the `/` menu). A search filters both.
import { folded, h, icon } from './dom.js';
import { PRESET_CATEGORIES, SECTION_PRESETS } from './section_presets.js';
import { m } from './texts.js';

/** `onAddSection(preset)` and `onAddElement(item)`; the answer's `show(elements)` draws it again. */
export function setupAddPanel({ catalog, onAddSection, onAddElement }) {
  const panel = document.querySelector('[data-add-panel]');
  const tabs = [...panel.querySelectorAll('[data-add-tab]')];
  const search = panel.querySelector('[data-add-search]');
  const shown = panel.querySelector('[data-add-shown]');
  let tab = 'sections';
  let query = '';
  let elements = [];

  const matches = (value) => !query.trim() || folded(value).includes(folded(query.trim()));
  const unavailable = new Set((catalog?.blocks ?? []).filter((block) => !block.available).map((block) => block.key));
  const nothing = () => h('p', { class: 'spe-muted' }, m.ste_slash_empty());
  const group = (title, content) => h('section', { class: 'adp-group' }, h('h3', {}, title), content);

  function thumb(preset) {
    return h('span', { class: `adp-thumb adp-bg-${preset.thumb.background}${preset.thumb.centered ? ' is-centered' : ''}`, 'aria-hidden': 'true' },
      preset.thumb.columns.map((parts, at) => h('span', { class: 'adp-col', style: { flex: preset.thumb.weights?.[at] ?? 1 } },
        parts.map((part) => h('span', { class: `adp-part adp-${part}` })))));
  }

  function sections() {
    const groups = PRESET_CATEGORIES
      .map(([id, label]) => ({ label: label(), presets: SECTION_PRESETS.filter((preset) => preset.category === id && matches(preset.label())) }))
      .filter((each) => each.presets.length > 0);
    if (groups.length === 0) return [nothing()];
    return groups.map((each) => group(each.label, h('div', { class: 'adp-presets' }, each.presets.map((preset) => {
      const off = preset.module ? unavailable.has(preset.module) : false;
      return h('button', { class: 'adp-preset', type: 'button', disabled: off, title: off ? m.ste_block_unavailable() : preset.label(), onclick: () => onAddSection(preset) },
        thumb(preset), h('span', { class: 'adp-label' }, preset.label()));
    }))));
  }

  function listed() {
    const groups = new Map();
    for (const item of elements) {
      if (!matches(`${item.label} ${item.description} ${item.keywords ?? ''}`)) continue;
      groups.set(item.group, [...(groups.get(item.group) ?? []), item]);
    }
    if (groups.size === 0) return [nothing()];
    return [...groups.entries()].map(([title, items]) => group(title, h('div', { class: 'adp-elements' }, items.map((item) => h('button', { class: 'adp-element', type: 'button', disabled: Boolean(item.disabled), onclick: () => onAddElement(item) },
      h('span', { class: 'adp-element-icon' }, icon(item.icon, 18)),
      h('span', { class: 'adp-element-text' }, h('span', { class: 'adp-element-label' }, item.label), h('span', { class: 'adp-element-desc' }, item.description)))))));
  }

  function draw() {
    for (const each of tabs) {
      const isPicked = each.dataset.addTab === tab;
      each.setAttribute('aria-selected', String(isPicked));
      each.tabIndex = isPicked ? 0 : -1;
    }
    shown.replaceChildren(...(tab === 'sections' ? sections() : listed()));
  }

  for (const each of tabs) {
    each.addEventListener('click', () => {
      tab = each.dataset.addTab;
      draw();
    });
  }
  search.addEventListener('input', () => {
    query = search.value;
    draw();
  });
  draw();

  return {
    show(items) {
      elements = items;
      draw();
    },
  };
}
