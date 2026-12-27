// `components/planning/date_polls.html`: the form of a new poll takes the place of the
// others, and holds the times proposed, sent as they are written: on the server's clock.
import { notices } from 'kotbo/notices';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const WRITTEN = { weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit', timeZone: 'UTC' };

const slotsOf = (form) => [...form.querySelectorAll('[data-slots] > button')];
const timeOf = (chip) => chip.querySelector('input').value;

function addSlot(form) {
  const time = form.querySelector('[data-slot]').value;
  if (!time) return;
  const chips = slotsOf(form);
  if (chips.some((chip) => timeOf(chip) === time)) return;
  const list = form.querySelector('[data-slots]');
  const chip = list.querySelector('template').content.firstElementChild.cloneNode(true);
  // Read as UTC and written as UTC: nothing is converted.
  chip.querySelector('span').textContent = new Date(`${time}Z`).toLocaleString(LANGUAGE, WRITTEN);
  chip.querySelector('input').value = time;
  list.insertBefore(chip, chips.find((other) => timeOf(other) > time) ?? null);
}

document.addEventListener('click', ({ target }) => {
  const part = target.closest('[data-date-polls]');
  if (!part) return;
  const form = part.querySelector('[data-new]');
  if (target.closest('[data-turns]')) {
    form.hidden = !form.hidden;
    part.querySelector('[data-shown]').hidden = !form.hidden;
  } else if (target.closest('[data-adds-slot]')) addSlot(form);
  else target.closest('[data-slots] > button')?.remove();
});

// Before htmx sends it.
document.addEventListener('submit', (event) => {
  const { target } = event;
  if (!target.matches('[data-date-polls] [data-new]') || slotsOf(target).length > 1) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(target.dataset.tooFew);
}, { capture: true });
