// The window that writes to Kotbo's team (`components/feedback/feedback_dialog.html`):
// sends a report, lists the member's own and answers in their conversation. What is
// typed stays when it is closed; it leaves once sent.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const LONGEST = 2000;
const NEARLY = 1900;
// The bot's own limits (`feedbackService.ts`).
const MOST_FILES = 3;
const MOST_BYTES = 10 * 1024 * 1024;

const dialog = () => document.getElementById('feedback');
const view = (name) => dialog().querySelector(`[data-feedback-view="${name}"]`);
const statusText = (status) => dialog().querySelector(`[data-status-text="${CSS.escape(status)}"]`)?.textContent ?? status;
const dated = (iso) => new Date(iso).toLocaleString(LANGUAGE, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
/** The report whose conversation is shown. */
let opened;
/** The files to send with the report being written. */
let files = [];

function showView(name) {
  for (const part of dialog().querySelectorAll('[data-feedback-view]')) part.hidden = part.dataset.feedbackView !== name;
  const tab = dialog().querySelector(`[name="feedback-view"][value="${name}"]`);
  if (tab) tab.checked = true;
}

async function read(path) {
  const response = await fetch(path);
  const answer = await response.json().catch(() => null);
  if (!response.ok) throw Object.assign(new Error(`${path}: ${response.status}`), { reason: answer?.error });
  return answer;
}

function mineLine(report) {
  const line = view('mine').querySelector('[data-mine-line]').content.cloneNode(true);
  line.querySelector('button').dataset.report = report.id;
  line.querySelector('[data-status]').textContent = statusText(report.status);
  line.querySelector('time').textContent = dated(report.createdAt);
  line.querySelector('.feedback__message').textContent = report.message;
  return line;
}

async function showMine() {
  showView('mine');
  const mine = view('mine');
  const [list, failed, empty] = ['[data-mine-list]', '[data-mine-failed]', '[data-mine-empty]'].map((name) => mine.querySelector(name));
  failed.hidden = true;
  empty.hidden = true;
  mine.setAttribute('aria-busy', 'true');
  try {
    const { feedbacks } = await read('/api/feedback/mine');
    list.replaceChildren(...feedbacks.map(mineLine));
    empty.hidden = feedbacks.length > 0;
  } catch {
    list.replaceChildren();
    failed.hidden = false;
  }
  mine.removeAttribute('aria-busy');
}

/** `text` with its links to be opened. */
function linked(text) {
  // The group keeps the links among the pieces, at the odd places.
  return text.split(/(https?:\/\/[^\s<>"]+)/g).map((piece, index) => {
    if (index % 2 === 0) return piece;
    return Object.assign(document.createElement('a'), { href: piece, target: '_blank', rel: 'noopener noreferrer nofollow', textContent: piece });
  });
}

function messageLine(template, { fromStaff, authorName, createdAt, content }, team) {
  const line = template.content.cloneNode(true);
  line.querySelector('li').classList.toggle('is-team', fromStaff);
  line.querySelector('small').textContent = `${fromStaff ? team : authorName} · ${dated(createdAt)}`;
  line.querySelector('p').replaceChildren(...linked(content));
  return line;
}

function showAttachments(detail, { id, attachments }) {
  const shown = detail.querySelector('.feedback-files');
  const template = detail.querySelector('[data-attachment-line]');
  shown.hidden = attachments.length === 0;
  shown.replaceChildren(...attachments.map((file) => {
    const line = template.content.cloneNode(true);
    const link = line.querySelector('a');
    link.href = `/api/feedback/${encodeURIComponent(id)}/attachments/${encodeURIComponent(file.id)}`;
    link.download = file.fileName;
    line.querySelector('span').textContent = file.fileName;
    return line;
  }));
}

async function showReport(id) {
  const { feedback } = await read(`/api/feedback/${encodeURIComponent(id)}`);
  const detail = view('detail');
  opened = feedback.id;
  detail.querySelector('[data-status]').textContent = statusText(feedback.status);
  detail.querySelector('.feedback__report p').replaceChildren(...linked(feedback.message));
  showAttachments(detail, feedback);
  const template = detail.querySelector('[data-message-line]');
  detail.querySelector('ul').replaceChildren(...feedback.messages.map((message) => messageLine(template, message, detail.dataset.team)));
  showView('detail');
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
    const response = await fetch(link.href);
    if (!response.ok) throw new Error(`${link.href}: ${response.status}`);
    const url = URL.createObjectURL(await response.blob());
    Object.assign(document.createElement('a'), { href: url, download: link.download }).click();
    URL.revokeObjectURL(url);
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

async function sendAnswer(form) {
  const content = form.elements.content.value.trim();
  if (!content) return;
  await send('POST', `/api/feedback/${encodeURIComponent(opened)}/messages`, { content });
  form.reset();
  await showReport(opened);
}

document.addEventListener('submit', async (event) => {
  const form = event.target;
  const name = form.dataset.feedbackView;
  if (!name) return;
  event.preventDefault();
  const button = form.querySelector('.btn-primary');
  if (button.disabled) return;
  button.disabled = true;
  try {
    await (name === 'send' ? sendReport : sendAnswer)(form);
  } catch ({ reason }) {
    notices.error(reason ?? form.dataset.failed);
  }
  measure(form);
});
document.addEventListener('input', ({ target }) => {
  const form = target.closest?.('form[data-feedback-view]');
  if (form) measure(form);
});
document.addEventListener('change', ({ target }) => {
  if (target.id === 'feedback-files') addFiles(target);
  if (target.name !== 'feedback-view') return;
  if (target.value === 'mine') showMine();
  else showView('send');
});
document.addEventListener('click', async ({ target }) => {
  const report = target.closest('[data-report]');
  if (target.closest('[data-writes-feedback]')) showView('send');
  else if (target.closest('[data-lists-feedback]')) showMine();
  else if (report && dialog()?.contains(report)) {
    try {
      await showReport(report.dataset.report);
    } catch ({ reason }) {
      notices.error(reason ?? view('detail').dataset.loadFailed);
    }
  }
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
