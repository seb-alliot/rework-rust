// `/admin/audit` (`pages/administration/audit.html`): the lines added to the
// journal join their day, and what is shown is exported.
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

const written = new Intl.NumberFormat(document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB');

const linesIn = (part) => [...part.querySelectorAll('[data-cells]')];

onPage('[data-journal]', (journal, signal) => {
  document.addEventListener('change', ({ target }) => {
    if (target.id !== 'audit-action') return;
    const address = new URL(location.href);
    if (target.value) address.searchParams.set('action', target.value);
    else address.searchParams.delete('action');
    show(address.href);
  }, { signal });

  /** A day split between two pages is one again, and the figures count it all. */
  function join() {
    const focused = document.activeElement;
    const days = new Map();
    for (const day of journal.querySelectorAll('[data-day]')) {
      const first = days.get(day.dataset.day);
      if (first) {
        first.querySelector('ul').append(...day.querySelector('ul').children);
        day.remove();
      } else days.set(day.dataset.day, day);
    }
    for (const day of days.values()) day.querySelector('[data-day-count]').textContent = written.format(linesIn(day).length);
    if (journal.contains(focused)) focused.focus({ preventScroll: true });
    const lines = linesIn(journal);
    const counts = {
      entries: lines.length,
      failures: lines.filter((line) => 'failed' in line.dataset).length,
      actors: new Set(lines.map((line) => line.dataset.actor)).size,
    };
    for (const [name, count] of Object.entries(counts)) document.querySelector(`[data-figure="${name}"]`).textContent = written.format(count);
  }

  const watch = new MutationObserver(() => {
    join();
    writeDates(journal);
    // What was just moved isn't something new.
    watch.takeRecords();
  });
  watch.observe(journal, { childList: true, subtree: true });
  signal.addEventListener('abort', () => watch.disconnect(), { once: true });

  function exportLines({ header, says }) {
    const lines = linesIn(journal).map((line) => JSON.parse(line.dataset.cells).map((cell) => `"${cell.replaceAll('"', '""')}"`).join(','));
    const file = URL.createObjectURL(new Blob([[header, ...lines].join('\n')], { type: 'text/csv;charset=utf-8' }));
    Object.assign(document.createElement('a'), { href: file, download: `kotbo-audit-${new Date().toISOString().slice(0, 10)}.csv` }).click();
    URL.revokeObjectURL(file);
    notices.success(says.replace('{count}', lines.length));
  }

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-exports]');
    if (button) exportLines(button.dataset);
  }, { signal });
});
