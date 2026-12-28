// The window that writes to Kotbo's team (`components/feedback/feedback_dialog.html`):
// sends a report, with the files picked one after the other. The member's own and their
// conversation come from `/feedback`, by htmx. What is typed stays when it is closed; it
// leaves once sent.
import 'kotbo/dates';
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { saveFile } from 'kotbo/save-file';
import { send } from 'kotbo/send';

const LONGEST = 2000;
const NEARLY = 1900;
// The bot's own limits (`feedbackService.ts`).
const MOST_FILES = 3;
const MOST_BYTES = 10 * 1024 * 1024;

const dialog = () => document.getElementById('feedback');
const view = (name) => dialog().querySelector(`[data-feedback-view="${name}"]`);
/** The files to send with the report being written. */
let files = [];

function showView(name) {
  for (const part of dialog().querySelectorAll('[data-feedback-view]')) part.hidden = part.dataset.feedbackView !== name;
  const tab = dialog().querySelector(`[name="feedback-view"][value="${name}"]`);
  if (tab) tab.checked = true;
}

async function showMine() {
  showView('mine');
  const mine = view('mine');
  mine.setAttribute('aria-busy', 'true');
  // Out of reach, `swapped_forms.js` says so.
  await window.htmx.ajax('GET', '/feedback', { source: mine, target: mine, swap: 'innerHTML' }).catch(() => null);
  mine.removeAttribute('aria-busy');
}

/** What the member typed may be sent, and how much of it there is. */
function measure(form) {
  const text = form.querySelector('textarea').value;
  form.querySelector('.btn-primary').disabled = !text.trim();
  const length = form.querySelector('[data-length]');
  if (!length) return;
  length.textContent = `${text.length} / ${LONGEST}`;
  length.classList.toggle('is-near', text.length > NEARLY);
}

function showFiles() {
  const form = view('send');
  const list = form.querySelector('[data-files]');
  const template = form.querySelector('[data-file-line]');
  list.hidden = files.length === 0;
  list.replaceChildren(...files.map((file) => {
    const line = template.content.cloneNode(true);
    line.querySelector('span').textContent = file.name;
    return line;
  }));
}

/** Added to those already picked: two selections in a row add up. */
function addFiles(input) {
  const all = [...files, ...input.files];
  input.value = '';
  if (all.length > MOST_FILES || all.reduce((total, file) => total + file.size, 0) > MOST_BYTES) {
    notices.warning(input.dataset.limit);
    return;
  }
  files = all;
  showFiles();
}

/** As a form when files come with it, which JSON can't hold. */
function reportWith(report) {
  if (files.length === 0) return report;
  const body = new FormData();
  for (const [name, value] of Object.entries(report)) if (value) body.append(name, value);
  for (const file of files) body.append('files', file);
  return body;
}

/** Fetched rather than followed, to say when it fails. */
async function download(link) {
  try {
    saveFile(link.download, await read(link.href, { as: 'file' }));
  } catch {
    notices.error(link.parentElement.dataset.downloadFailed);
  }
}

async function sendReport(form) {
  const { type, message } = Object.fromEntries(new FormData(form));
  if (!message.trim()) return notices.warning(form.dataset.empty);
  const guildId = document.body.dataset.guild || localStorage.getItem('kotbo_guild_id');
  await send('POST', '/api/report-feedback', reportWith({ type, message: message.trim(), url: location.href, guildId }));
  notices.success(form.dataset.sent);
  form.reset();
  files = [];
  showFiles();
  dialog().close();
}

document.addEventListener('submit', async (event) => {
  const form = event.target;
  if (!form.matches('form[data-feedback-view="send"]')) return;
  event.preventDefault();
  const button = form.querySelector('.btn-primary');
  if (button.disabled) return;
  button.disabled = true;
  try {
    await sendReport(form);
  } catch ({ reason }) {
    notices.error(reason ?? form.dataset.failed);
  }
  measure(form);
});
document.addEventListener('input', ({ target }) => {
  const form = target.closest?.('#feedback form');
  if (form && target.matches('textarea')) measure(form);
});
document.addEventListener('change', ({ target }) => {
  if (target.id === 'feedback-files') addFiles(target);
  if (target.name !== 'feedback-view') return;
  if (target.value === 'mine') showMine();
  else showView('send');
});
document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-writes-feedback]')) showView('send');
  else if (target.closest('[data-lists-feedback]')) showMine();
});
document.addEventListener('htmx:afterSwap', ({ target }) => {
  if (target.id === 'feedback-report') showView('detail');
});
document.addEventListener('click', (event) => {
  const removes = event.target.closest('[data-removes-file]');
  if (removes) {
    const line = removes.closest('li');
    const place = [...line.parentElement.children].indexOf(line);
    files = files.filter((_, index) => index !== place);
    showFiles();
  }
  const link = event.target.closest('.feedback-files a');
  if (!link) return;
  event.preventDefault();
  download(link);
});
// It opens again on what is written.
document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-opens-feedback]') && dialog()) showView('send');
});
