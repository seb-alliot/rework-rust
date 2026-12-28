// The dates of `components/data/local_date.html`, written where the browser is:
// `data-local` says how. What a page adds later is written by `writeDates`.
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const time = { hour: '2-digit', minute: '2-digit' };
const FORMS = {
  short: { day: '2-digit', month: 'short' },
  day: { day: '2-digit', month: 'short', year: 'numeric' },
  long: { day: 'numeric', month: 'long', year: 'numeric' },
  numbers: { dateStyle: 'short' },
  'numbers-time': { day: '2-digit', month: '2-digit', ...time },
  moment: { day: 'numeric', month: 'short', ...time },
  'day-time': { day: '2-digit', month: 'short', year: 'numeric', ...time },
  weekday: { weekday: 'long', day: 'numeric', month: 'short' },
  time,
  'exact-time': { ...time, second: '2-digit' },
  precise: undefined,
};

export function writeDates(root = document) {
  for (const date of root.querySelectorAll('time[data-local]')) {
    date.textContent = new Date(date.dateTime).toLocaleString(LANGUAGE, FORMS[date.dataset.local]);
  }
  // `data-dated-title="Supprimé le {date}"`, with its instant in `data-date`.
  for (const titled of root.querySelectorAll('[data-dated-title]')) {
    titled.title = titled.dataset.datedTitle.replace('{date}', new Date(titled.dataset.date).toLocaleString(LANGUAGE));
  }
}

/** `Décembre 2026`, and `2026-11` to tell the months apart. */
export function monthOf(date) {
  const name = date.toLocaleDateString(LANGUAGE, { month: 'long', year: 'numeric' });
  return { key: `${date.getFullYear()}-${date.getMonth()}`, name: name[0].toUpperCase() + name.slice(1) };
}

writeDates();
document.addEventListener('kotbo:added', ({ target }) => writeDates(target));
