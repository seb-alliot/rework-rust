// The invitations, as `Invitations.svelte` and `InviteDetailsModal.svelte`:
// copying a link, the exports, and the provenance forms. htmx sends the rest and
// draws the page again.
//   <button data-copies-link="https://discord.gg/…">   copies that address
//   <button data-does="copy:CODE">                      copies the link of CODE
//   <button data-exports-invites>                       the CSV of the list shown
//   <button data-exports-people="csv|xlsx">             the invited of the sheet
//   <input data-cancels>                                Escape follows the link of its form
//   <input data-unchanged="…">                          its button waits for a change
import { notices } from 'kotbo/notices';
import { downloadSheet } from 'kotbo/xlsx';

const page = () => document.querySelector('.iv-page');
const SAID_FOR = 1600;

/** Says it on the button itself for a moment, as `copy.js` does. */
function sayOn(button, words) {
  const own = [...button.childNodes];
  button.textContent = words;
  setTimeout(() => button.replaceChildren(...own), SAID_FOR);
}

async function copy(button, link) {
  try {
    await navigator.clipboard.writeText(link);
    sayOn(button, page().dataset.copied);
  } catch {
    notices.warning(page().dataset.copyFailed);
  }
}

function download(name, content, type) {
  const link = Object.assign(document.createElement('a'), {
    href: URL.createObjectURL(new Blob([content], { type })),
    download: name,
  });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

const quoted = (cell) => `"${String(cell ?? '').replace(/"/g, '""')}"`;
const csvOf = (rows, headers, cells) => [headers, ...rows.map(cells)].map((row) => row.map(quoted).join(',')).join('\n');
const readJson = (id) => JSON.parse(document.getElementById(id)?.textContent ?? '[]');

function exportInvites() {
  const rows = readJson('iv-export');
  if (rows.length === 0) return notices.warning(page().dataset.emptyExport);
  const headers = ['code', 'provenance', 'inviter', 'createdAt', 'uses', 'joins', 'left', 'retention', 'status', 'expiresAt'];
  const csv = csvOf(rows, headers, (row) => [row.code, row.source, row.inviter, row.created_at, row.uses, row.joins, row.left, row.retention, row.status, row.expires_at]);
  download(`kotbo_invites_${new Date().toISOString().slice(0, 10)}.csv`, csv, 'text/csv;charset=utf-8;');
}

function exportPeople(kind) {
  const source = document.getElementById('iv-people');
  const rows = readJson('iv-people');
  if (rows.length === 0) return notices.error(source.dataset.empty);
  const { file } = source.dataset;
  if (kind === 'xlsx') return downloadSheet(file, 'invites', rows);
  const headers = Object.keys(rows[0]);
  download(`${file}.csv`, csvOf(rows, headers, (row) => headers.map((header) => row[header])), 'text/csv;charset=utf-8');
}

document.addEventListener('click', (event) => {
  const button = event.target.closest('[data-copies-link], [data-does^="copy:"], [data-exports-invites], [data-exports-people]');
  if (!button) return;
  if (button.dataset.copiesLink) copy(button, button.dataset.copiesLink);
  else if (button.dataset.does) copy(button, `https://discord.gg/${button.dataset.does.slice('copy:'.length)}`);
  else if (button.dataset.exportsPeople) exportPeople(button.dataset.exportsPeople);
  else exportInvites();
});

document.addEventListener('keydown', ({ key, target }) => {
  if (key === 'Escape' && target.matches('[data-cancels]')) target.form.querySelector('a').click();
});

// The button of a provenance waits for it to differ from the one kept.
const reasons = new WeakMap();
function check(field) {
  const button = field.form?.querySelector('button[type="submit"]');
  if (!button) return;
  if (!reasons.has(button)) reasons.set(button, button.title);
  const isSame = field.value.trim() === field.dataset.unchanged;
  button.disabled = isSame;
  button.title = isSame ? reasons.get(button) : '';
}
const checkAll = (part) => part.querySelectorAll('[data-unchanged]').forEach(check);
document.addEventListener('input', ({ target }) => {
  if (target.matches('[data-unchanged]')) check(target);
});
document.addEventListener('kotbo:added', ({ target }) => checkAll(target));
checkAll(document);
