// `/admin/audit` (`pages/administration/audit.html`): the journal is searched as
// one types, its lines open beside it, those added join their day, and what is
// shown is exported.
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';

const PAUSE = 350;
const field = document.getElementById('audit-search');
const clear = document.querySelector('.admin-tools__search [data-clears]');
const journal = document.querySelector('[data-journal]');
const drawer = document.getElementById('audit-drawer');
const written = new Intl.NumberFormat(document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB');
let pause;

const linesIn = (part) => [...part.querySelectorAll('[data-cells]')];

/** The journal with `value` for the filter `name`. */
function filter(name, value) {
  const address = new URL(location.href);
  if (value) address.searchParams.set(name, value);
  else address.searchParams.delete(name);
  return show(address.href);
}

field.addEventListener('input', () => {
  clear.hidden = !field.value;
  clearTimeout(pause);
  pause = setTimeout(() => filter('search', field.value.trim()), PAUSE);
});
clear.addEventListener('click', () => {
  field.value = '';
  field.focus();
  field.dispatchEvent(new Event('input'));
});
document.addEventListener('keydown', (event) => {
  if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
  if (event.target.matches('input, textarea, [contenteditable]')) return;
  event.preventDefault();
  field.focus();
});
document.addEventListener('change', ({ target }) => {
  if (target.id === 'audit-action') filter('action', target.value);
});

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

journal.addEventListener('click', ({ target }) => {
  const line = target.closest('[data-opens-line]')?.closest('li');
  if (!line) return;
  const opened = drawer.querySelector('[data-opened]');
  opened.replaceChildren(line.querySelector('template').content.cloneNode(true));
  writeDates(opened);
  drawer.showModal();
});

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
});
