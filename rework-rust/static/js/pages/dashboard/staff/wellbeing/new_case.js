// `components/wellbeing/new_case.html`: a case opened from the button of the
// page, the file of someone, or a distress signal. The bot proposes the member
// of the cell who carries the least. The form goes out by htmx; once the case is
// created, it opens in the page: `open_case.js`.
import { onPage } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';

onPage('#wb-new', (dialog, signal) => {
  const form = document.getElementById('wb-new-form');
  const { api, viewer, suggested: suggestedHint, notSuggested } = form.dataset;
  const { subjectName, summary, assigneeId: assignee, reviewAt, category, severity, signalId } = form.elements;
  const search = form.querySelector('[data-member-search]');
  const [searched, subject] = search.querySelectorAll('input');
  const categories = [...form.querySelectorAll('[data-category]')];
  const severities = [...form.querySelectorAll('[data-severity]')];
  const signalNote = form.querySelector('[data-signal-note]');
  const selfError = form.querySelector('[data-is-self]');
  const outlineError = document.getElementById('wb-new-summary-error');
  const planAdded = form.querySelector('[data-plan-added]');
  const assigneeHint = document.getElementById('wb-new-assignee-help');
  const pickedTags = form.querySelector('[data-picked-tags]');

  /** The member of the cell the bot proposed. */
  let suggested = '';

  const pressed = (buttons) => buttons.find((button) => button.getAttribute('aria-pressed') === 'true');
  const press = (buttons, wanted) => buttons.forEach((button) => button.setAttribute('aria-pressed', String(button === wanted)));

  /** A summary still empty, or left as an outline: another category may replace it. */
  function isOutline(text) {
    const written = text.trim();
    return written === '' || categories.some((button) => button.dataset.outline.trim() === written);
  }

  function pickCategory(button) {
    press(categories, button);
    category.value = button?.dataset.category ?? '';
    if (!button) return;
    if (isOutline(summary.value)) summary.value = button.dataset.outline;
    planAdded.textContent = button.dataset.plan;
    planAdded.hidden = !button.dataset.plan;
  }

  function pickSeverity(code) {
    press(severities, severities.find((button) => button.dataset.severity === code));
    severity.value = code;
  }

  function pickTag(tag) {
    tag.setAttribute('aria-pressed', String(tag.getAttribute('aria-pressed') !== 'true'));
    pickedTags.replaceChildren(...[...form.querySelectorAll('[data-new-tag][aria-pressed="true"]')]
      .map(({ dataset }) => Object.assign(document.createElement('input'), { type: 'hidden', name: 'tagIds', value: dataset.newTag })));
  }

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

  async function openFrom({ subject: about, name, severity: wanted, fromSignal = '' }) {
    // What a signal filled in, then left, doesn't go to another case.
    if (signalId.value && !fromSignal) {
      search.dispatchEvent(new Event('kotbo:clear'));
      subjectName.value = '';
      pickSeverity('NORMAL');
    }
    // The bot marks it as handled once the case is created.
    signalId.value = fromSignal;
    signalNote.hidden = !fromSignal;
    if (about !== undefined) setSubject(about, name ?? '');
    if (name !== undefined) subjectName.value = name;
    if (wanted) pickSeverity(wanted);
    pickCategory(pressed(categories) ?? categories[0]);
    dialog.showModal();
    const query = subject.value ? `?subjectUserId=${encodeURIComponent(subject.value)}` : '';
    const answer = await readOrNull(`${api}/assignee-suggestion${query}`);
    suggested = typeof answer?.userId === 'string' ? answer.userId : '';
    if (suggested && !assignee.value && suggested !== subject.value) assignee.value = suggested;
    tellAssignee();
  }

  /** As on a first visit, for the next case. */
  function clear() {
    form.reset();
    search.dispatchEvent(new Event('kotbo:clear'));
    pickSeverity('NORMAL');
    press(categories);
    for (const tag of form.querySelectorAll('[data-new-tag]')) tag.setAttribute('aria-pressed', 'false');
    pickedTags.replaceChildren();
    signalId.value = '';
  }

  document.addEventListener('click', ({ target }) => {
    const opens = target.closest('[data-new-case]');
    if (opens) openFrom(opens.dataset);
  }, { signal });
  form.addEventListener('click', ({ target }) => {
    const picked = target.closest('[data-category]');
    if (picked) return pickCategory(picked);
    const grave = target.closest('[data-severity]');
    if (grave) return pickSeverity(grave.dataset.severity);
    const tag = target.closest('[data-new-tag]');
    if (tag) return pickTag(tag);
    const soon = target.closest('[data-looked-at]');
    if (soon) reviewAt.value = soon.dataset.lookedAt;
  });
  // Before htmx: a case about who opens it, or whose summary is only an outline, isn't sent.
  dialog.addEventListener('submit', (event) => {
    if (selfError.hidden && !isOutline(summary.value)) return;
    event.preventDefault();
    event.stopPropagation();
    if (!selfError.hidden) return;
    outlineError.hidden = false;
    summary.setAttribute('aria-invalid', 'true');
    summary.focus();
  }, { capture: true });
  document.addEventListener('wb:case-added', ({ detail }) => {
    if (!('fromSignal' in detail)) return;
    dialog.close();
    clear();
    if (detail.fromSignal) document.getElementById('wb-signals').dispatchEvent(new Event('wb:signals-changed'));
  }, { signal });
  form.addEventListener('kotbo:picked', ({ detail }) => { subjectName.value = detail.displayName || detail.username; });
  subject.addEventListener('change', tellSubject);
  assignee.addEventListener('change', tellAssignee);
  summary.addEventListener('input', () => {
    outlineError.hidden = true;
    summary.removeAttribute('aria-invalid');
  });
});
