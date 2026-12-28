// The game channels: what the cards of the games say as their channels are picked, each
// in its window; the number to guess, shown on demand; the form of a riddle, which
// leaves with the riddle it changes.
const cardOf = (field) => document.querySelector(`[data-game="${CSS.escape(field)}"]`);

/** The card, and the window, as the channel picked in `select` makes them. */
function showGame(select) {
  const card = cardOf(select.name);
  if (!card) return;
  const isOn = Boolean(select.value);
  const channel = card.querySelector('[data-off]');
  card.classList.toggle('fun-card--on', isOn);
  channel.textContent = isOn ? select.selectedOptions[0].text : channel.dataset.off;
  card.querySelector('[data-when-on]').hidden = !isOn;
  card.querySelector('[data-when-off]').hidden = isOn;
  select.closest('dialog').querySelector('[data-stops-game]').hidden = !isOn;
}

document.addEventListener('change', ({ target }) => {
  if (target.matches('#fun-settings dialog select')) showGame(target);
});

document.addEventListener('click', (event) => {
  const { target } = event;
  const stops = target.closest('[data-stops-game]');
  if (stops) {
    const select = stops.form.elements[stops.dataset.stopsGame];
    select.value = '';
    for (const type of ['input', 'change']) select.dispatchEvent(new Event(type, { bubbles: true }));
    stops.closest('dialog').close();
  }
  const reveals = target.closest('[data-reveals]');
  if (reveals) reveals.setAttribute('aria-pressed', String(reveals.getAttribute('aria-pressed') !== 'true'));
});

// The button that opened the window may have given its place to the other one. `close`
// doesn't bubble.
document.addEventListener('close', ({ target }) => {
  const select = target.matches?.('#fun-settings dialog') && target.querySelector('select');
  if (select) cardOf(select.name)?.querySelector('[data-opens]:not([hidden])')?.focus();
}, { capture: true });

// A window isn't a form: Enter sends nothing from there.
document.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && event.target.matches('#fun-settings dialog input')) event.preventDefault();
});

// The form of a riddle being removed leaves at once.
document.addEventListener('click', ({ target }) => {
  const form = target.closest('.fun-riddles__edited [data-undo]') && document.getElementById('fun-riddle');
  if (!form) return;
  history.replaceState(history.state, '', form.dataset.closedAt);
  form.remove();
}, { capture: true });

// Its row stays hidden until the list comes back without it, and shows again when it is
// refused.
const removedBy = ({ target, detail }) =>
  (target.id === 'fun-riddle-deeds' ? detail.requestConfig.triggeringEvent?.submitter : null);
document.addEventListener('htmx:beforeRequest', (event) => {
  removedBy(event)?.setAttribute('aria-busy', 'true');
});
document.addEventListener('htmx:afterRequest', (event) => {
  if (!event.detail.successful) removedBy(event)?.removeAttribute('aria-busy');
});
