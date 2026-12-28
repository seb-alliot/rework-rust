// The settings shown, found again each time the server draws them, and how their fields
// are read.

/** Those of the page shown. */
export let root;
export let form;
export let layout;
export let kinds;
export let texts;

/** Finds them again: the server drew the page anew. */
export function takePage() {
  root = document.getElementById('ticket-settings');
  form = document.getElementById('ticket-config');
  layout = root.querySelector('.tkc-layout');
  kinds = form.querySelector('[data-kinds]');
  texts = JSON.parse(root.dataset.texts);
}

export const fill = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));

/** A field of the server's settings, outside the kinds. */
export function value(name) {
  const field = form.elements.namedItem(name);
  if (!field) return '';
  if (field instanceof RadioNodeList) return field.value;
  return field.type === 'checkbox' ? field.checked : field.value;
}

export const kindRows = () => [...kinds.children].filter((child) => child.matches('[data-row]'));
/** What the names of the fields of a kind start with. */
const startOf = (row) => `ticketTypes_${row.dataset.kind}_`;
/** The fields of the kind itself, its questions left out. */
export const fieldsOf = (row) => [...row.querySelectorAll('input, select, textarea')].filter(({ name }) => name.startsWith(startOf(row)) && !name.startsWith(`${startOf(row)}formCustomFields`));
export const fieldOf = (row, name) => row.querySelector(`[name="${startOf(row)}${name}"]`);
export const questionsOf = (row) => [...row.querySelectorAll('.tkc-question-list > [data-row]')];
