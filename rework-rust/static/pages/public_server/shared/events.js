// The public pages of an event. What fails is said in the `[data-event-failed]` of the
// page: the image of a tree, or an answer to a quiz (`#quiz-answer`).
import { show } from 'kotbo/live-parts';
import { reasonIn } from '../../../shared/server/refused_reason.js';

const SAID_FOR = 5000;
const place = document.querySelector('[data-event-failed]');
let hiding;

function fail(why) {
  clearTimeout(hiding);
  place.textContent = why || place.dataset.eventFailed;
  place.hidden = false;
  hiding = setTimeout(() => { place.hidden = true; }, SAID_FOR);
}

document.addEventListener('kotbo:image-failed', () => fail());

document.addEventListener('htmx:beforeRequest', ({ detail }) => detail.requestConfig.triggeringEvent?.submitter?.setAttribute('aria-busy', 'true'));
document.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr, requestConfig } }) => {
  requestConfig.triggeringEvent?.submitter?.removeAttribute('aria-busy');
  if (successful) return;
  fail(reasonIn(xhr));
  // The question may be over.
  show(location.href, { isAsked: false });
});

// Each time the part is read again, its options are new to htmx.
document.addEventListener('kotbo:added', ({ target }) => window.htmx?.process(target));
