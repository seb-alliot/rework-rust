// The timeline of a member, by the months of the browser, as its dates: those the
// server wrote, and those « Afficher plus » adds under them.
import { monthOf, writeDates } from 'kotbo/dates';

/** The events of `timeline`, by the month where the browser is. */
function regroup(timeline) {
  const months = [...timeline.querySelectorAll('[data-month]')];
  const byMonth = new Map();
  for (const event of timeline.querySelectorAll('.member-event')) {
    const { key, name } = monthOf(new Date(event.querySelector('time').dateTime));
    if (!byMonth.has(key)) {
      const month = months[0].cloneNode(true);
      month.dataset.month = key;
      month.querySelector('h3').textContent = name;
      month.querySelector('ol').replaceChildren();
      byMonth.set(key, month);
    }
    byMonth.get(key).querySelector('ol').append(event);
  }
  months[0]?.before(...byMonth.values());
  for (const month of months) month.remove();
}
const regroupAll = () => document.querySelectorAll('[data-timeline]').forEach(regroup);
regroupAll();

document.addEventListener('kotbo:added', ({ target }) => {
  writeDates(target);
  regroupAll();
});
