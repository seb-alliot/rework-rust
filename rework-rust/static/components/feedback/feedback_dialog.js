// The window that writes to Kotbo's team (`components/feedback/feedback_dialog.html`):
// sends a report, lists the member's own and answers in their conversation. What is
// typed stays when it is closed; it leaves once sent.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const LONGEST = 2000;
const NEARLY = 1900;

const dialog = () => document.getElementById('feedback');
const view = (name) => dialog().querySelector(`[data-feedback-view="${name}"]`);
const statusText = (status) => dialog().querySelector(`[data-status-text="${CSS.escape(status)}"]`)?.textContent ?? status;
const dated = (iso) => new Date(iso).toLocaleString(LANGUAGE, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
/** The report whose conversation is shown. */
let opened;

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

function messageLine(template, { fromStaff, authorName, createdAt, content }, team) {
  const line = template.content.cloneNode(true);
  line.querySelector('li').classList.toggle('is-team', fromStaff);
  line.querySelector('small').textContent = `${fromStaff ? team : authorName} · ${dated(createdAt)}`;
  line.querySelector('p').textContent = content;
  return line;
}

async function showReport(id) {
  const { feedback } = await read(`/api/feedback/${encodeURIComponent(id)}`);
  const detail = view('detail');
  opened = feedback.id;
  detail.querySelector('[data-status]').textContent = statusText(feedback.status);
  detail.querySelector('.feedback__report p').textContent = feedback.message;
  const template = detail.querySelector('template');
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

async function sendReport(form) {
  const { type, message } = Object.fromEntries(new FormData(form));
  if (!message.trim()) return notices.warning(form.dataset.empty);
  const guildId = document.body.dataset.guild || localStorage.getItem('kotbo_guild_id');
  await send('POST', '/api/report-feedback', { type, message: message.trim(), url: location.href, guildId });
  notices.success(form.dataset.sent);
  form.reset();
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
// It opens again on what is written.
document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-opens-feedback]') && dialog()) showView('send');
});
