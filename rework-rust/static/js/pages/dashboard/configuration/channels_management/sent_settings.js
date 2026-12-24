// The forms whose settings nest or make lists: they go out as one JSON, in the field
// `changes` that `SentSettings` reads, made as `declared_actions.js` makes a body.
//   <form data-sends-body>
//   <button type="submit" data-empties="…">   empties a field of its item, or of the
//                           form, before it is sent
//   <button type="submit" data-body='{…}'>    adds to what is sent
//   <span data-keeps="ID">   sends the same for the form of this id as it is written,
//                           to the draft that keeps it
import { bodyOf, markSaved, whatIsMissing } from 'kotbo/actions';
import { notices } from 'kotbo/notices';

const SENT = 'form[data-sends-body]';
const FORM_FIELDS = ['csrf_token', 'runique_form'];

function empty(button) {
  const { empties } = button.dataset;
  const field = button.closest('[data-item]')?.querySelector(`[name="${empties}"]`) ?? button.form.elements[empties];
  field.value = '';
  field.dispatchEvent(new Event('change', { bubbles: true }));
}

// Before htmx hears of it.
document.addEventListener('submit', (event) => {
  const { target: form, submitter } = event;
  if (!form.matches(SENT)) return;
  if (submitter?.dataset.empties) {
    empty(submitter);
    return;
  }
  const missing = whatIsMissing(form);
  if (!missing) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  notices.error(missing);
}, true);

document.addEventListener('htmx:configRequest', ({ target, detail: { parameters, triggeringEvent } }) => {
  const form = target.dataset.keeps ? document.getElementById(target.dataset.keeps) : target;
  if (!form?.matches(SENT)) return;
  for (const name of Object.keys(parameters)) if (!FORM_FIELDS.includes(name)) delete parameters[name];
  const { runique_form: _, ...settings } = bodyOf(form);
  parameters.changes = JSON.stringify({ ...settings, ...JSON.parse(triggeringEvent?.submitter?.dataset.body ?? '{}') });
});

// Leaving the page loses nothing of what its draft has.
document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
  const form = detail.successful && target.dataset.keeps && document.getElementById(target.dataset.keeps);
  if (form) markSaved(form);
});
