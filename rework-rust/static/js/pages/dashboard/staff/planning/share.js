// The planning in another calendar, and its absences and notes in a file.
import { notices } from 'kotbo/notices';

const MINUTE = 60_000;

const link = document.querySelector('[data-plan-link]');
if (link) {
  const address = new URL(link.dataset.planLink, location.origin).href;
  const webcal = address.replace(/^https?:/, 'webcal:');
  link.textContent = address;
  const places = {
    google: `https://calendar.google.com/calendar/r?cid=${encodeURIComponent(webcal)}`,
    apple: webcal,
    outlook: `https://outlook.live.com/calendar/0/addfromweb?url=${encodeURIComponent(address)}&name=Kotbo`,
  };
  for (const button of document.querySelectorAll('[data-follows]')) button.href = places[button.dataset.follows];
}

/* The absences and the notes, in a file. */
const cell = (value) => {
  const text = String(value ?? '');
  // A spreadsheet would run a text that starts like a formula.
  return `"${(/^[=+\-@\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;
};
const nameIn = (person, id) => person?.displayName || person?.username || id || '';

function rowsOf({ absences = [], notes = [] }) {
  return [
    ...absences.map((absence) => ['ABSENCE', absence.startDate, absence.endDate, nameIn(absence.staffMember, absence.staffUserId), '', `${absence.type ?? ''} (${absence.status ?? ''})`.trim(), absence.reason ?? absence.message, absence.decisionNote]),
    ...notes.map((note) => ['NOTE_STAFF', note.createdAt, '', nameIn(note.staffMember, note.staffUserId), nameIn(note.author, note.authorUserId), 'NOTE', note.content, '']),
  ];
}

function download(name, type, content) {
  const anchor = Object.assign(document.createElement('a'), { download: name, href: URL.createObjectURL(new Blob([content], { type })) });
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(anchor.href), MINUTE);
}

const exports = document.querySelector('[data-plan-exports]');
exports?.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-exports]');
  if (!button) return;
  const { planExports, columns, empty } = exports.dataset;
  button.disabled = true;
  const found = await fetch(planExports).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  button.disabled = false;
  if (!found) return notices.error(document.body.dataset.saveFailed);
  const rows = rowsOf(found);
  if (!rows.length) return notices.error(empty);
  const name = `kotbo_absences_notes_staff_${new Date().toISOString().slice(0, 10)}`;
  if (button.dataset.exports === 'json') return download(`${name}.json`, 'application/json', JSON.stringify(found, null, 2));
  // The mark tells spreadsheets that it is UTF-8.
  download(`${name}.csv`, 'text/csv', `\ufeff${[JSON.parse(columns), ...rows].map((row) => row.map(cell).join(',')).join('\r\n')}`);
});
