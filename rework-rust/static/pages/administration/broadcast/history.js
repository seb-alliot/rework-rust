// The history of the announcements, sorted by one of its columns, and the report of
// the one opened beside it, narrowed to what went through, failed or was left out.
import { onPage } from 'kotbo/page';

const { lang } = document.documentElement;
const names = new Intl.Collator(lang, { sensitivity: 'base' });

onPage('[data-broadcast]', (_, signal) => {
  /** The column it is sorted by, kept when the table is read again. */
  let sorted = { by: 'date', isDown: true };

  function sort() {
    const table = document.querySelector('[data-sorted-table]');
    if (!table) return;
    const read = (row) => row.getAttribute(`data-sort-${sorted.by}`);
    const compare = (one, other) => (Number.isNaN(read(one) - read(other)) ? names.compare(read(one), read(other)) : read(one) - read(other));
    const [body] = table.tBodies;
    body.append(...[...body.rows].sort((one, other) => (sorted.isDown ? -compare(one, other) : compare(one, other))));
    for (const button of table.querySelectorAll('[data-sorts]')) {
      const heading = button.closest('th');
      if (button.dataset.sorts === sorted.by) heading.setAttribute('aria-sort', sorted.isDown ? 'descending' : 'ascending');
      else heading.removeAttribute('aria-sort');
    }
  }

  function narrow(pick) {
    const { picksStatus: wanted } = pick.dataset;
    const report = pick.closest('dialog');
    let kept = 0;
    for (const line of report.querySelectorAll('[data-status]')) {
      line.hidden = Boolean(wanted) && line.dataset.status !== wanted;
      kept += !line.hidden;
    }
    report.querySelector('[data-no-delivery]').hidden = kept > 0;
    for (const other of report.querySelectorAll('[data-picks-status]')) {
      if (other === pick) other.setAttribute('aria-current', 'true');
      else other.removeAttribute('aria-current');
    }
  }

  document.addEventListener('click', ({ target }) => {
    const pick = target.closest('[data-picks-status]');
    if (pick) return narrow(pick);
    const by = target.closest('[data-sorted-table] [data-sorts]')?.dataset.sorts;
    if (!by) return;
    sorted = { by, isDown: sorted.by === by ? !sorted.isDown : false };
    sort();
  }, { signal });
  document.addEventListener('kotbo:replaced', ({ target }) => { if (target.id === 'bc-history') sort(); }, { signal });
});
