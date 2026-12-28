// The planning in another calendar, and its absences and notes in a file.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';
import { saveFile } from 'kotbo/save-file';

onPage('[data-plan-link]', (link) => {
  const address = new URL(link.dataset.planLink, location.origin).href;
  const webcal = address.replace(/^https?:/, 'webcal:');
  link.textContent = address;
  const places = {
    google: `https://calendar.google.com/calendar/r?cid=${encodeURIComponent(webcal)}`,
    apple: webcal,
    outlook: `https://outlook.live.com/calendar/0/addfromweb?url=${encodeURIComponent(address)}&name=Kotbo`,
  };
  for (const button of document.querySelectorAll('[data-follows]')) button.href = places[button.dataset.follows];
});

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

onPage('[data-plan-exports]', (exports) => exports.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-exports]');
  if (!button) return;
  const { planExports, columns, empty } = exports.dataset;
  button.disabled = true;
  const found = await readOrNull(planExports);
  button.disabled = false;
  if (!found) return notices.error(document.body.dataset.saveFailed);
  const rows = rowsOf(found);
  if (!rows.length) return notices.error(empty);
  const name = `kotbo_absences_notes_staff_${new Date().toISOString().slice(0, 10)}`;
  if (button.dataset.exports === 'json') return saveFile(`${name}.json`, JSON.stringify(found, null, 2), 'application/json');
  // The mark tells spreadsheets that it is UTF-8.
  saveFile(`${name}.csv`, `\ufeff${[JSON.parse(columns), ...rows].map((row) => row.map(cell).join(',')).join('\r\n')}`, 'text/csv');
}));
