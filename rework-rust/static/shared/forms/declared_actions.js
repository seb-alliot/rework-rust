// The edits of the forms, declared in their HTML. What a form holds is read by
// `declared_actions/sent_fields.js`, which says how its fields are written.
//   <form data-guards>                         asks before its edits are lost
//   <form data-guards data-keeps>              its edits stay when its part is drawn
//                                              again (`swapped_forms.js`); `quietly`:
//                                              nothing is asked when the page is left
//   <span data-shown-edited hidden>, <button data-needs-edits>, <button data-needs-saved>
//                                              in it: shown, or turned on, while it
//                                              has edits, or while it has none; with
//                                              `data-is-new` on it, it always has; with
//                                              `data-has-rows`, there is something to save
//                                              besides its edits
//   <div data-part-of="ID">                    the same for those that belong to the form
//                                              of this id without being in it
//   <button data-reverts>                      forgets them: the page reloads
//   <form data-submits-on-change>              filters, applied as they are picked; its
//                                              fields may be elsewhere (`form="…"`)
import { openAgain } from 'kotbo/show';
import { bodyOf, fillInstants } from './declared_actions/sent_fields.js';

export { bodyOf, whatIsMissing } from './declared_actions/sent_fields.js';

fillInstants(document);
// A part drawn again by `live_parts.js`.
document.addEventListener('kotbo:replaced', ({ target }) => fillInstants(target));

const contentOf = (form) => JSON.stringify(bodyOf(form));
const saved = new Map([...document.querySelectorAll('form[data-guards]')].map((form) => [form, contentOf(form)]));

const EDITS = '[data-shown-edited], [data-needs-edits], [data-needs-saved]';

/** Whether `form`, which guards its edits, has any. */
export const isEdited = (form) => saved.has(form) && saved.get(form) !== contentOf(form);

/** Turns on or off what depends on whether `form` has edits. */
export function showEdits(form) {
  if (!saved.has(form)) return;
  const around = [form, ...document.querySelectorAll('[data-part-of]')].filter((part) => part === form || part.dataset.partOf === form.id);
  const parts = around.flatMap((part) => [...part.querySelectorAll(EDITS)]);
  if (!parts.length) return;
  const hasEdits = form.dataset.isNew !== undefined || isEdited(form);
  const isSaved = !hasEdits && form.dataset.hasRows === undefined;
  for (const part of parts) {
    if (part.dataset.shownEdited !== undefined) part.hidden = !hasEdits;
    else part.disabled = part.dataset.needsEdits !== undefined ? isSaved : !isSaved;
  }
}

/** Says that what `form` holds is what the server has. */
export function markSaved(form) {
  saved.set(form, contentOf(form));
  showEdits(form);
}

/** Says that the server has nothing of `form` yet: leaving the page loses it. */
export function markUnsaved(form) {
  saved.set(form, null);
  showEdits(form);
}

/** Guards the form of `drawn`, or `drawn` itself, that the server put in the place
 * of `form`: its edits are still those made since the last save. */
export function guardInstead(form, drawn) {
  if (!saved.has(form)) return;
  const name = form.hasAttribute('id') ? 'id' : 'action';
  const fresh = drawn.matches('form') ? drawn
    : [...drawn.querySelectorAll('form[data-guards]')].find((other) => other.getAttribute(name) === form.getAttribute(name));
  if (!fresh) return;
  const content = isEdited(form) ? saved.get(form) : contentOf(fresh);
  saved.delete(form);
  saved.set(fresh, content);
  showEdits(fresh);
}

// The edited forms whose place left the page, by their id, else by their address.
const parked = new Map();
const keyOf = (form) => form.getAttribute('id') ?? form.getAttribute('action');

/** Takes out of `part`, about to be drawn again, its `data-keeps` forms with edits,
 * but for `sent`: `unpark` puts them back. */
export function park(part, sent) {
  for (const form of part.querySelectorAll('form[data-keeps]')) {
    if (form === sent || !isEdited(form)) continue;
    parked.set(keyOf(form), form);
    form.remove();
  }
}

/** Puts the parked forms back in the place `document` has for them again. */
export function unpark() {
  for (const fresh of document.querySelectorAll('form[data-keeps]')) {
    const form = parked.get(keyOf(fresh));
    if (!form || form === fresh) continue;
    parked.delete(keyOf(fresh));
    fresh.replaceWith(form);
  }
}

/** The edited forms that wait for their place. */
export const parkedForms = () => [...parked.values()];

/** Forgets those among `forms`. */
export function forgetParked(forms = parkedForms()) {
  for (const form of forms) if (parked.get(keyOf(form)) === form) parked.delete(keyOf(form));
}

const isThere = (form) => form.isConnected || parked.get(keyOf(form)) === form;

/** Guards the forms `part` came with, and forgets those that left the page. */
export function guardNew(part) {
  fillInstants(part);
  for (const form of [...saved.keys()]) if (!isThere(form)) saved.delete(form);
  for (const form of [part, ...part.querySelectorAll('form')]) {
    if (form.matches('form[data-guards]') && !saved.has(form)) markSaved(form);
  }
}
document.addEventListener('kotbo:leaves', () => forgetParked());

saved.forEach((_, form) => showEdits(form));
for (const type of ['input', 'change']) document.addEventListener(type, ({ target }) => showEdits(target.form ?? target.closest('form')));

addEventListener('beforeunload', (event) => {
  // One that was taken out of the page has nothing left to lose.
  for (const [form, content] of saved) if (form.dataset.keeps !== 'quietly' && isThere(form) && contentOf(form) !== content) event.preventDefault();
});

document.addEventListener('click', ({ target }) => {
  const reverts = target.closest('button[data-reverts]');
  if (!reverts) return;
  saved.delete(reverts.form);
  openAgain();
});
// The text a list is searched by has no name: only what is picked counts.
document.addEventListener('change', ({ target }) => target.name && target.form?.matches('[data-submits-on-change]') && target.form.requestSubmit());
