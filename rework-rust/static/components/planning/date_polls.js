// `components/planning/date_polls.html`: the form of a new poll takes the place of the
// others, and holds the times proposed, sent as instants.
import { notices } from 'kotbo/notices';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const WRITTEN = { weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' };

const slotsOf = (form) => [...form.querySelectorAll('[data-slots] > button')];
const instantOf = (chip) => chip.querySelector('input').value;

function addSlot(form) {
  const date = new Date(form.querySelector('[data-slot]').value);
  if (Number.isNaN(date.getTime())) return;
  const instant = date.toISOString();
  const chips = slotsOf(form);
  if (chips.some((chip) => instantOf(chip) === instant)) return;
  const list = form.querySelector('[data-slots]');
  const chip = list.querySelector('template').content.firstElementChild.cloneNode(true);
  chip.querySelector('span').textContent = date.toLocaleString(LANGUAGE, WRITTEN);
  chip.querySelector('input').value = instant;
  list.insertBefore(chip, chips.find((other) => instantOf(other) > instant) ?? null);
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
