// The times of the whole forms of the planning (`plan_times` of
// `components/planning/forms.html`): a day of the week, a start and a length moved by
// half hours, over the two hidden fields that are sent.
import { notices } from 'kotbo/notices';
import { instantIn } from 'kotbo/zoned-time';

const MINUTE = 60_000;
const DAY = 24 * 60;
const SHORTEST = 30;

const { lang } = document.documentElement;

// Times are handled as they are written, whatever the zone.
export const asUtc = (time) => new Date(`${time}Z`);
export const written = (date) => date.toISOString().slice(0, 16);
export const zoneOf = (form) => form.elements.timezone?.value || form.dataset.zone;

const minutesOf = (start, end) => Math.round((asUtc(end) - asUtc(start)) / MINUTE);
const later = (time, minutes) => written(new Date(asUtc(time).getTime() + minutes * MINUTE));

/** `45 min`, `1 h 30`: as `length` of `clock.rs`. */
function lengthOf(minutes) {
  const [hours, rest] = [Math.floor(minutes / 60), minutes % 60];
  if (!hours) return `${rest} min`;
  return rest ? `${hours} h ${String(rest).padStart(2, '0')}` : `${hours} h`;
}

/** What the title of the dialog says under it. */
function showSubtitle(form, start, end) {
  const line = form.id === 'plan-new-form' && form.closest('dialog')?.querySelector('.modal__description');
  if (!line || !start) return;
  const day = asUtc(start).toLocaleDateString(lang, { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' });
  const hours = [start, end].filter(Boolean).map((time) => time.slice(11)).join(' – ');
  line.textContent = `${day[0].toUpperCase()}${day.slice(1)} · ${hours}`;
}

/** The week follows a start that leaves it. */
function showDays(times, start) {
  const day = start.slice(0, 10);
  const monday = asUtc(`${day}T00:00`);
  monday.setUTCDate(monday.getUTCDate() - ((monday.getUTCDay() + 6) % 7));
  times.querySelectorAll('[data-plan-day]').forEach((choice, index) => {
    const date = new Date(monday.getTime() + index * DAY * MINUTE);
    choice.value = date.toISOString().slice(0, 10);
    choice.checked = choice.value === day;
    choice.parentElement.querySelector('small').textContent = date.getUTCDate();
  });
}

/** Called once `followDates` listens: a start moved takes its end along. */
export function prepareTimes(form) {
  const start = form.querySelector('[data-starts]');
  const end = form.querySelector('[data-ends]');
  const times = form.querySelector('[data-plan-times]');

  function show() {
    showSubtitle(form, start.value, end?.value);
    if (!times || !start.value) return;
    showDays(times, start.value);
    times.querySelector('[data-shown="start"]').textContent = start.value.slice(11);
    if (end) times.querySelector('[data-shown="length"]').textContent = lengthOf(minutesOf(start.value, end.value));
  }
  function change(field, value) {
    field.value = value;
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  form.addEventListener('change', ({ target }) => {
    if (target.matches('[data-plan-day]')) change(start, `${target.value}${start.value.slice(10)}`);
    else show();
  });
  times?.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-shifts]');
    if (!button) return;
    const by = Number(button.dataset.by);
    if (button.dataset.shifts === 'start') change(start, later(start.value, by));
    else change(end, later(start.value, Math.max(SHORTEST, Math.min(DAY, minutesOf(start.value, end.value) + by))));
  });
}

// A hidden field can't say what is wrong with it. Before htmx sends the form.
document.addEventListener('submit', (event) => {
  const times = event.target.querySelector('[data-plan-times]');
  if (!times?.dataset.past || instantIn(zoneOf(event.target), times.querySelector('[data-starts]').value) > new Date()) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(times.dataset.past);
}, { capture: true });
