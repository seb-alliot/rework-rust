// The tickets of the member, in their space: htmx puts the one opened under the list,
// where a second click on it, or its own button, closes it.
import { onPart } from 'kotbo/page';

function mark(id) {
  for (const button of document.querySelectorAll('[data-opens-ticket]')) button.setAttribute('aria-expanded', String(button.dataset.opensTicket === id));
}

function close() {
  const place = document.getElementById('me-ticket');
  // Another one may be on its way.
  window.htmx.trigger(place, 'htmx:abort');
  place.replaceChildren();
  mark(null);
}

onPart('.me-ticket', ({ dataset }) => mark(dataset.ticket));

// Before htmx hears of the click, which would ask for the ticket again.
document.addEventListener('click', (event) => {
  if (!event.target.closest('[data-closes-ticket], [data-opens-ticket][aria-expanded="true"]')) return;
  event.stopPropagation();
  close();
}, { capture: true });

// Its reply is there, under the others.
document.addEventListener('kotbo:feedback', ({ target }) => {
  if (target.matches('.me-ticket__reply')) target.reset();
});
