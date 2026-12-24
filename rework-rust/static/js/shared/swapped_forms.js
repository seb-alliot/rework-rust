// The forms Runique draws and htmx sends (`hx-post`): the server answers with the
// form alone, which takes the place of the one sent.
//   <form data-saved="…">   what to say once it is saved
//   <form data-unsaved="…">  the question asked before another form of its part is
//                           sent, once it has edits, with `data-unsaved-leave`
//   <form data-keeps>       its edits stay when its part is drawn again without
//                           it being sent, and nothing is asked: it waits for the part
//                           to have it again. `data-forgets-edits`, on a form: once it
//                           went through, nothing is kept
//   <form data-asks-bot>    what it sends is handed over to the bot, which asks for
//                           the token in a header; also on a button that sends the
//                           form it is in by itself (`hx-post`)
//   <button type="submit" data-confirms="…">  a question to answer first, with the
//                           `data-confirms-label`, `-word` and `-tone` of
//                           `declared_actions.js`
//   <button type="submit" data-undo="…">      a text shown for a moment, in which the
//                           click can be cancelled
// A larger part of a page is replaced the same way, by its tabs or by its buttons:
// these name a form of the part (`form="…"`), one for all of them.
//   <div data-page-part>    dimmed meanwhile
// Their other half is `pages/dashboard/shared/htmx_forms.rs`.
import { forgetParked, guardInstead, guardNew, isEdited, markSaved, park, unpark } from 'kotbo/actions';
import { asks, notices } from 'kotbo/notices';
import { applyComputedStyles } from 'kotbo/styles';
import { runLater } from 'kotbo/undo';

// Before the form is replaced: what it holds is what the server has.
document.addEventListener('kotbo:saved', ({ target }) => {
  if (target.dataset.saved) notices.success(target.dataset.saved);
  if (target.matches('form[data-guards]')) markSaved(target);
});

// What the page couldn't hold beforehand: `saying` of `htmx_forms.rs`. It is saved too.
document.addEventListener('kotbo:says', ({ target, detail: { text, tone = 'success' } }) => {
  notices[tone](text);
  if (target.matches('form[data-guards]')) markSaved(target);
});

// A part inside a guarded form is no edit of the member: a form without any stays so.
// A line they add with a `[data-adds]` is one.
const unedited = new Set();
document.addEventListener('htmx:beforeSwap', ({ detail }) => {
  const form = detail.target.parentElement?.closest('form[data-guards]');
  if (form && !isEdited(form) && !detail.requestConfig.elt.matches('[data-adds]')) unedited.add(form);
});

document.addEventListener('htmx:beforeSwap', ({ detail }) => {
  const { elt } = detail.requestConfig;
  if (!detail.shouldSwap) return;
  if (elt.matches('[data-forgets-edits]')) forgetParked();
  else park(detail.target, elt);
});
// Before the new forms are guarded and dressed.
document.addEventListener('htmx:afterSwap', unpark);

// A search field drawn again with its results has the text of when they were asked:
// what was typed since is put back, then searched.
let typed = null;
document.addEventListener('htmx:beforeSwap', ({ detail }) => {
  const field = document.activeElement;
  const isReplaced = detail.shouldSwap && field?.type === 'search' && field.id && detail.target.contains(field);
  typed = isReplaced ? { id: field.id, value: field.value, start: field.selectionStart, end: field.selectionEnd } : null;
});
document.addEventListener('htmx:afterSwap', () => {
  const field = typed && document.getElementById(typed.id);
  if (!field || field.value === typed.value) {
    typed = null;
    return;
  }
  field.value = typed.value;
  field.setSelectionRange(typed.start, typed.end);
});
document.addEventListener('htmx:afterSettle', () => {
  const field = typed && document.getElementById(typed.id);
  typed = null;
  field?.form?.requestSubmit();
});

// As for the parts of `live_parts.js`: the fields of the new form are dressed.
// Not on `htmx:afterSwap`: htmx still writes the classes and the styles then.
document.addEventListener('htmx:afterSettle', ({ target, detail }) => {
  guardInstead(detail.requestConfig.elt, target);
  guardNew(target);
  applyComputedStyles(target);
  target.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  target.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  for (const form of unedited) if (form.isConnected) markSaved(form);
  unedited.clear();
});

// What a script added, as `live_parts.js` does: htmx only knows what it put itself.
document.addEventListener('kotbo:added', ({ target }) => window.htmx?.process(target));

// Asked before htmx hears of the click, which is made again once confirmed.
const confirmed = new WeakSet();
document.addEventListener('click', async (event) => {
  const button = event.target.closest('button[type="submit"][data-confirms]:not([data-writes])');
  if (!button?.form || confirmed.delete(button)) return;
  event.preventDefault();
  event.stopPropagation();
  if (!button.formNoValidate && !button.form.reportValidity()) return;
  const { confirms, confirmsLabel, confirmsTone, confirmsWord } = button.dataset;
  if (!await asks(confirms, { confirmLabel: confirmsLabel, tone: confirmsTone, word: confirmsWord })) return;
  confirmed.add(button);
  button.click();
}, { capture: true });

// The same for a click that waits. The part it is in may be drawn again meanwhile:
// the button that sends the same then goes in its place.
const due = new WeakSet();
const sameAs = (button) => (button.isConnected ? button : [...document.querySelectorAll('button[data-undo]')]
  .find((other) => ['formaction', 'form', 'name', 'value'].every((name) => other.getAttribute(name) === button.getAttribute(name))));
document.addEventListener('click', (event) => {
  const button = event.target.closest('button[type="submit"][data-undo]:not([data-writes])');
  if (!button?.form || due.delete(button)) return;
  event.preventDefault();
  event.stopPropagation();
  runLater({
    text: button.dataset.undo,
    apply: () => button.setAttribute('aria-busy', 'true'),
    commit: () => {
      button.removeAttribute('aria-busy');
      const now = sameAs(button);
      if (!now) return;
      due.add(now);
      now.click();
    },
    revert: () => button.removeAttribute('aria-busy'),
  });
}, { capture: true });

// The part being asked for is dimmed until it is there.
for (const [type, isBusy] of [['htmx:beforeRequest', true], ['htmx:afterRequest', false]]) {
  document.addEventListener(type, ({ detail: { target } }) => {
    if (!target?.matches('[data-page-part]')) return;
    if (isBusy) target.setAttribute('aria-busy', 'true');
    else target.removeAttribute('aria-busy');
  });
}

document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (target.matches('[data-asks-bot]')) detail.headers['X-CSRF-Token'] = detail.parameters.csrf_token;
});

// A tab that would lose edits opens the usual way: the browser asks first.
document.addEventListener('htmx:confirm', (event) => {
  const { verb, path, target, elt } = event.detail;
  if (verb !== 'get' || ![...target.querySelectorAll('form[data-guards]:not([data-keeps])')].some(isEdited)) return;
  event.preventDefault();
  // A search typed in waits for Enter instead: no question at each letter.
  if (event.detail.triggeringEvent?.type === 'input') return;
  // What a form looks for isn't in `path`.
  if (elt.matches('form')) elt.submit();
  else location.assign(path);
});

// Sending another form of the same part draws this one again: asked first too.
document.addEventListener('htmx:confirm', async (event) => {
  const { verb, target, elt, issueRequest } = event.detail;
  if (verb === 'get') return;
  const edited = [...target.querySelectorAll('form[data-guards][data-unsaved]')].find((form) => form !== elt && isEdited(form));
  if (!edited) return;
  event.preventDefault();
  if (await asks(edited.dataset.unsaved, { confirmLabel: edited.dataset.unsavedLeave, tone: 'warning' })) issueRequest(true);
});

function reasonOf(xhr) {
  try {
    const { error } = JSON.parse(xhr.responseText);
    return typeof error === 'string' ? error : '';
  } catch {
    return '';
  }
}

// Refused before the form was read, or never answered: it stays as it is.
document.addEventListener('htmx:responseError', ({ detail }) => notices.error(reasonOf(detail.xhr) || document.body.dataset.saveFailed));
document.addEventListener('htmx:sendError', () => notices.error(document.body.dataset.saveFailed));
