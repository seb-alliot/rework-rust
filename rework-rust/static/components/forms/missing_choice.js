// `[data-needs-one]` of a form htmx sends: what is still to be picked is said, and
// nothing is sent. Heard before htmx.
import { whatIsMissing } from 'kotbo/actions';
import { notices } from 'kotbo/notices';

document.addEventListener('submit', (event) => {
  const form = event.target;
  if (!form.matches('form[hx-post]')) return;
  const missing = whatIsMissing(form);
  if (!missing) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(missing);
}, { capture: true });
