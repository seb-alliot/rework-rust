// The line at the bottom of the member's space: what was just saved, or why it wasn't.
// `telling_in_page` of `htmx_forms.rs` sends the first as `kotbo:feedback`. The card of
// `/rank` has its own notifications, as in the dashboard.
import { reasonIn } from '../../shared/server/refused_reason.js';

let fading;

function say({ text, tone = 'success' }) {
  const line = document.querySelector('.me [data-notice]');
  if (!line || !text) return;
  const isError = tone === 'error';
  clearTimeout(fading);
  line.textContent = text;
  line.dataset.tone = tone;
  line.setAttribute('role', isError ? 'alert' : 'status');
  line.hidden = false;
  fading = setTimeout(() => { line.hidden = true; }, isError ? 7000 : 4000);
}

document.addEventListener('kotbo:feedback', ({ detail }) => say(detail));

// Heard before `swapped_forms.js`, which would say it over the page.
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, (event) => {
    if (event.target.closest('.me-card')) return;
    event.stopPropagation();
    // A section that can't be read stays as it is, without a word for most.
    const isSection = event.target.matches('[hx-trigger="load"]');
    say({ text: isSection ? event.target.dataset.failed : reasonIn(event.detail.xhr) || document.body.dataset.saveFailed, tone: 'error' });
  }, { capture: true });
}
