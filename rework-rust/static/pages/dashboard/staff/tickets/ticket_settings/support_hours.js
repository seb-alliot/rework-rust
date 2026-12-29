// The slots of each day the support answers (`tkc_section_hours`): what a new one starts
// with, and those drawn from the hours the staff is free. `repeated_rows.js` adds and
// removes them.
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { form } from './shown.js';

const slotsIn = (day) => [...day.querySelectorAll('[data-hours-slot]')];

function write(slot, { from, to }) {
  const times = slot.querySelectorAll('[type="time"]');
  // The usual value too: a time taken away comes back to it.
  [from, to].forEach((time, at) => { times[at].defaultValue = times[at].value = time; });
}

/** A slot just added starts an hour after the one before, for the lunch break. */
export function startSlot(slot) {
  const before = slotsIn(slot.closest('[data-hours-of]')).at(-2);
  const hour = before ? Number(before.querySelector('[name$="_to"]').value.slice(0, 2)) + 1 : 9;
  const at = (wanted) => `${String(wanted % 24).padStart(2, '0')}:00`;
  write(slot, { from: at(hour), to: at(hour + 3) });
}

/** Puts `slots` in `day`, which is closed without any. */
function fillDay(day, slots) {
  const template = day.querySelector('template');
  if (slots.length) slotsIn(day).forEach((slot) => slot.remove());
  slots.forEach((times, at) => {
    const slot = template.content.cloneNode(true).querySelector('[data-hours-slot]');
    for (const field of slot.querySelectorAll('[name]')) field.name = field.name.replace('NEW', `staff${at}`);
    write(slot, times);
    template.before(slot);
  });
  // `repeated_rows.js` counts them again.
  day.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  const toggle = form.elements.namedItem(day.dataset.when);
  toggle.checked = slots.length > 0;
  toggle.dispatchEvent(new Event('change', { bubbles: true }));
}

/** Fills the days with the hours somebody of the staff is free; nothing is saved yet. */
export async function fillFromStaff({ target }) {
  const button = target.closest('[data-hours-of-staff]');
  if (!button) return;
  const { hoursOfStaff, done, empty } = button.dataset;
  button.disabled = true;
  try {
    const { slots } = await read(hoursOfStaff);
    if (!slots.length) {
      notices.error(empty);
      return;
    }
    for (const day of form.querySelectorAll('[data-hours-of]')) fillDay(day, slots.filter((slot) => slot.day === Number(day.dataset.hoursOf)));
    form.dispatchEvent(new Event('input', { bubbles: true }));
    notices.success(done);
  } catch (error) {
    notices.error(error.reason ?? error.message);
  } finally {
    button.disabled = false;
  }
}
