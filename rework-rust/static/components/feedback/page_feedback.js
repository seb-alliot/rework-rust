// What the forms of a page are answered, written on the page as the `InlineFeedback`
// of the Svelte dashboard. `inline_feedback.css` dresses it.
//   <div data-feedback="save-form deeds-form" hidden></div>
//       speaks for the forms of these ids. A second place naming the same forms, in a
//       dialog, says the same.
//   <form id="save-form" data-failed="…">   said when a refusal gives no reason
// `telling_in_page` of `htmx_forms.rs` sends what is done, as the event `kotbo:feedback`;
// a script sends it on a form for what it refuses by itself, or empty to clear.
const told = new Map();
document.addEventListener('kotbo:leaves', () => { told.clear(); });

/** A button that sends by itself speaks where its form does. */
const formOf = (sender) => (sender.matches?.('form') ? sender : sender.closest?.('form'));
const placesOf = (form) => (form?.id ? [...document.querySelectorAll(`[data-feedback~="${CSS.escape(form.id)}"]`)] : []);

function write(place) {
  const { text = '', tone = 'success' } = told.get(place.dataset.feedback) ?? {};
  place.hidden = !text;
  place.className = `inline-feedback inline-feedback--${tone}`;
  place.setAttribute('role', tone === 'error' ? 'alert' : 'status');
  if (place.textContent !== text) place.textContent = text;
}

/** Whether a place of the page speaks for what was sent. */
function tell(sender, said) {
  const places = placesOf(formOf(sender));
  for (const place of places) {
    told.set(place.dataset.feedback, said);
    write(place);
  }
  return places.length > 0;
}

// The places the server draws again say what they said.
const writeAll = () => document.querySelectorAll('[data-feedback]').forEach(write);

document.addEventListener('kotbo:feedback', ({ target, detail }) => tell(target, detail));
document.addEventListener('htmx:beforeRequest', ({ target, detail }) => {
  if (detail.requestConfig.verb !== 'get') tell(target, {});
});

function reasonOf(xhr) {
  try {
    const { error } = JSON.parse(xhr.responseText);
    return typeof error === 'string' ? error : '';
  } catch {
    return '';
  }
}

// Heard before `swapped_forms.js`, which would say it over the page.
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, (event) => {
    if (event.detail.requestConfig.verb === 'get') return;
    const text = reasonOf(event.detail.xhr) || formOf(event.target)?.dataset.failed || document.body.dataset.saveFailed;
    if (tell(event.target, { text, tone: 'error' })) event.stopPropagation();
  }, { capture: true });
}

document.addEventListener('kotbo:replaced', writeAll);
