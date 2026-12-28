// What the automations' scripts share: building elements, the sprite's icons,
// the page's texts and what the server gave the editor.
import { onPage } from 'kotbo/page';
import { spriteIcon } from './icons.js';

/** `el('button', { class: 'x', onclick }, 'text', child)`; `null` children are skipped. */
export function el(tag, attributes = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attributes)) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith('on') && typeof value === 'function') node.addEventListener(key.slice(2), value);
    else if (key === 'value' && 'value' in node) node.value = value;
    else if (key === 'checked') node.checked = Boolean(value);
    else node.setAttribute(key, value === true ? '' : String(value));
  }
  for (const child of children.flat()) {
    if (child === undefined || child === null || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

let spriteUrl = null;

/** A sprite icon; `name` is a Papicon name (`AlertTriangle`) or a sprite one. */
export function icon(name, size = 14, extra = '') {
  spriteUrl ??= document.querySelector('svg.icon use')?.getAttribute('href')?.split('#')[0] ?? '/static/icons.svg';
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', `icon ${extra}`.trim());
  svg.setAttribute('width', size);
  svg.setAttribute('height', size);
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `${spriteUrl}#${/^[A-Z]/.test(name) ? spriteIcon(name) : name}`);
  svg.append(use);
  return svg;
}

/** `{n}` and its kind replaced by `values`. */
export function fill(template, values = {}) {
  return String(template ?? '').replace(/\{(\w+)\}/g, (whole, key) => (key in values ? String(values[key]) : whole));
}

function json(id, fallback) {
  const node = document.getElementById(id);
  if (!node) return fallback;
  try {
    return JSON.parse(node.textContent);
  } catch {
    return fallback;
  }
}

/** The page's texts, by key. */
export let text = {};

/** Roles, channels and module states: `Editing` in `workflows/mod.rs`. */
export let editing;

/** The names of the starting points, by id. */
export let templateNames;

// Read again at each visit, before the scripts that import them start.
onPage('[data-workflow-app]', () => {
  text = json('wf-texts', {});
  editing = json('wf-editing', null) ?? { roles: [], channels: [], voice: [], categories: [], off: [] };
  templateNames = json('wf-template-names', {});
});

/** Without the mark the server puts before a name (`#`, `@`, `📁 `, `🔊 `). */
export function bare(name) {
  return String(name).replace(/^(#|@|📁 |🔊 )/u, '');
}

/** Case- and accent-insensitive, word by word: `workflowSearch.ts`. */
export function matchesQuery(query, texts) {
  const fold = (value) => value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = fold(texts.join(' '));
  return words.every((word) => haystack.includes(word));
}
