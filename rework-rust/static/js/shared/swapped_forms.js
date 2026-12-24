// The forms Runique draws and htmx sends (`hx-post`): the server answers with the
// form alone, which takes the place of the one sent.
//   <form data-saved="…">   what to say once it is saved
// Their other half is `pages/dashboard/shared/htmx_forms.rs`.
import { guardInstead, markSaved } from 'kotbo/actions';
import { notices } from 'kotbo/notices';
import { applyComputedStyles } from 'kotbo/styles';

// Before the form is replaced: what it holds is what the server has.
document.addEventListener('kotbo:saved', ({ target }) => {
  if (target.dataset.saved) notices.success(target.dataset.saved);
  if (target.matches('form[data-guards]')) markSaved(target);
});

// As for the parts of `live_parts.js`: the fields of the new form are dressed.
// Not on `htmx:afterSwap`: htmx still writes the classes and the styles then.
document.addEventListener('htmx:afterSettle', ({ target, detail }) => {
  guardInstead(detail.requestConfig.elt, target);
  applyComputedStyles(target);
  target.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  target.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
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
