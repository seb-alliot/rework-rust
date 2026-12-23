// `components/wellbeing/new_case.html`: a case opened from the button of the
// page, the file of someone, or a distress signal. The bot proposes the member
// of the cell who carries the least. Once the case is created, the page comes
// back with it open.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const dialog = document.getElementById('wb-new');
const form = document.getElementById('wb-new-form');
const { api, viewer, created, failed, suggested: suggestedHint, notSuggested } = form.dataset;
const { subjectName, summary, assigneeId: assignee, reviewAt } = form.elements;
const search = form.querySelector('[data-member-search]');
const [searched, subject] = search.querySelectorAll('input');
const categories = [...form.querySelectorAll('[data-category]')];
const severities = [...form.querySelectorAll('[data-severity]')];
const signalNote = form.querySelector('[data-signal-note]');
const selfError = form.querySelector('[data-is-self]');
const outlineError = document.getElementById('wb-new-summary-error');
const planAdded = form.querySelector('[data-plan-added]');
const assigneeHint = document.getElementById('wb-new-assignee-help');
const creates = dialog.querySelector('[type="submit"]');

/** The distress signal the case starts from, which the bot then marks as handled. */
let signal = '';
/** The member of the cell the bot proposed. */
let suggested = '';
let isCreating = false;

const pressed = (buttons) => buttons.find((button) => button.getAttribute('aria-pressed') === 'true');
const press = (buttons, wanted) => buttons.forEach((button) => button.setAttribute('aria-pressed', String(button === wanted)));
const twoDigits = (number) => String(number).padStart(2, '0');

/** A summary still empty, or left as an outline: another category may replace it. */
function isOutline(text) {
  const written = text.trim();
  return written === '' || categories.some((button) => button.dataset.outline.trim() === written);
}

function pickCategory(button) {
  press(categories, button);
  if (isOutline(summary.value)) summary.value = button.dataset.outline;
  planAdded.textContent = button.dataset.plan;
  planAdded.hidden = !button.dataset.plan;
}

const pickSeverity = (code) => press(severities, severities.find((button) => button.dataset.severity === code));

function tellAssignee() {
  assigneeHint.textContent = suggested && assignee.value === suggested ? suggestedHint : notSuggested;
}

/** The case can't be given to who it is about, nor be about who opens it. */
function tellSubject() {
  const about = subject.value;
  selfError.hidden = !about || about !== viewer;
  for (const option of assignee.options) option.hidden = option.disabled = Boolean(about) && option.value === about;
  if (about && assignee.value === about) assignee.value = '';
  tellAssignee();
}

/** Names the member as if they had been looked for. */
function setSubject(id, name) {
  searched.value = name;
  searched.setCustomValidity('');
  subject.value = id;
  search.querySelector('.member-search__clear').hidden = !name;
  tellSubject();
}

async function openFrom({ subject: about, name, severity, fromSignal = '' }) {
  // What a signal filled in, then left, doesn't go to another case.
  if (signal && !fromSignal) {
    search.dispatchEvent(new Event('kotbo:clear'));
    subjectName.value = '';
    pickSeverity('NORMAL');
  }
  signal = fromSignal;
  signalNote.hidden = !signal;
  if (about !== undefined) setSubject(about, name ?? '');
  if (name !== undefined) subjectName.value = name;
  if (severity) pickSeverity(severity);
  pickCategory(pressed(categories) ?? categories[0]);
  dialog.showModal();
  const query = subject.value ? `?subjectUserId=${encodeURIComponent(subject.value)}` : '';
  const answer = await fetch(`${api}/assignee-suggestion${query}`)
    .then((response) => (response.ok ? response.json() : null))
    .catch(() => null);
  suggested = typeof answer?.userId === 'string' ? answer.userId : '';
  if (suggested && !assignee.value && suggested !== subject.value) assignee.value = suggested;
  tellAssignee();
}

function dayIn(days) {
  const now = new Date();
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days);
  return `${date.getFullYear()}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())}`;
}

async function create() {
  if (isCreating || !selfError.hidden) return;
  // The outline isn't a summary.
  if (isOutline(summary.value)) {
    outlineError.hidden = false;
    summary.setAttribute('aria-invalid', 'true');
    return void summary.focus();
  }
  isCreating = true;
  creates.disabled = true;
  try {
    const { item } = await send('POST', `${api}/cases`, {
      subjectUserId: subject.value || undefined,
      subjectName: subjectName.value.trim(),
      title: form.elements.title.value.trim(),
      category: pressed(categories)?.dataset.category ?? '',
      severity: pressed(severities).dataset.severity,
      summary: summary.value.trim(),
      assigneeId: assignee.value || undefined,
      reviewAt: reviewAt.value || undefined,
      signalId: signal || undefined,
      tagIds: [...form.querySelectorAll('[data-new-tag][aria-pressed="true"]')].map((tag) => tag.dataset.newTag),
    });
    dialog.close();
    notices.success(created);
    location.assign(`${location.pathname}?${new URLSearchParams({ case: item.id })}`);
  } catch (error) {
    notices.error((typeof error.reason === 'string' && error.reason) || failed);
  } finally {
    isCreating = false;
    creates.disabled = false;
  }
}

document.addEventListener('click', ({ target }) => {
  const opens = target.closest('[data-new-case]');
  if (opens) openFrom(opens.dataset);
});
form.addEventListener('click', ({ target }) => {
  const category = target.closest('[data-category]');
  if (category) return pickCategory(category);
  const severity = target.closest('[data-severity]');
  if (severity) return press(severities, severity);
  const tag = target.closest('[data-new-tag]');
  if (tag) return tag.setAttribute('aria-pressed', String(tag.getAttribute('aria-pressed') !== 'true'));
  const soon = target.closest('[data-looked-at-in]');
  if (soon) reviewAt.value = dayIn(Number(soon.dataset.lookedAtIn));
});
form.addEventListener('submit', (event) => {
  event.preventDefault();
  create();
});
form.addEventListener('kotbo:picked', ({ detail }) => { subjectName.value = detail.displayName || detail.username; });
subject.addEventListener('change', tellSubject);
assignee.addEventListener('change', tellAssignee);
summary.addEventListener('input', () => {
  outlineError.hidden = true;
  summary.removeAttribute('aria-invalid');
});
