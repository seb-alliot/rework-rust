// What the cell does in a case opened: who follows it and when it looks at it
// again, the referent of the network, the messages to who reported it, its
// notes, tasks and documents, and its copy to print. Each write goes one at a
// time through `open_case.js`, which reads the case again after it.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { address, askToSignIn, change, pane, readAgain, showPart, shown, tellWhy, text, write } from './open_case.js';
import { print } from './printed_copy.js';

const NOTES_ONLY = 'kotbo:wellbeing:notes-only';
const SIGN_IN_AGAIN = 'WELLBEING_REAUTH';
/** As many things done in a row fold into one line of the history. */
const FOLDED_FROM = 3;

let notesOnly = false;
try {
  notesOnly = localStorage.getItem(NOTES_ONLY) === '1';
} catch { /* No storage: the whole history, as on a first visit. */ }
/** The folded lines the member opened, by case: reading it again keeps them open. */
const unfolded = { of: null, groups: new Set() };

const caseShown = () => shown.querySelector('[data-file]');
const twoDigits = (value) => String(value).padStart(2, '0');

/** The day in `days` days, where the member is. */
function dayIn(days) {
  const now = new Date();
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days);
  return `${date.getFullYear()}-${twoDigits(date.getMonth() + 1)}-${twoDigits(date.getDate())}`;
}

/**
 * The notes always show; things done in a row fold into one line until the
 * member opens it, and leave the history when only the notes are asked.
 */
function drawHistory() {
  const history = shown.querySelector('[data-timeline]');
  if (!history) return;
  const id = caseShown().dataset.file;
  if (unfolded.of !== id) {
    unfolded.of = id;
    unfolded.groups.clear();
  }
  for (const folded of history.querySelectorAll('.wb-entry--folded')) folded.remove();
  const entries = [...history.querySelectorAll('[data-entry]')];
  const fold = (run) => {
    // Known by its oldest entry: a newer thing done doesn't fold it again.
    const group = run.at(-1)?.dataset.entry;
    const isFolded = run.length >= FOLDED_FROM && !unfolded.groups.has(group);
    for (const entry of run) entry.hidden = notesOnly || isFolded;
    if (notesOnly || !isFolded) return;
    const line = shown.querySelector('[data-folded-history]').content.firstElementChild.cloneNode(true);
    line.dataset.unfolds = group;
    line.querySelector('strong').textContent = history.dataset.folded.replace('{count}', run.length);
    line.querySelector('span').textContent = `· ${run.at(-1).dataset.day} – ${run[0].dataset.day}`;
    run[0].before(line);
  };
  let run = [];
  for (const entry of entries) {
    if ('note' in entry.dataset) {
      fold(run);
      run = [];
    } else {
      run.push(entry);
    }
  }
  fold(run);
  for (const button of shown.querySelectorAll('[data-history]')) button.setAttribute('aria-pressed', String((button.dataset.history === 'notes') === notesOnly));
  shown.querySelector('[data-does="fold-history"]').hidden = notesOnly || !unfolded.groups.size;
  shown.querySelector('[data-no-note]').hidden = !notesOnly || entries.some((entry) => 'note' in entry.dataset);
}

/** A task is named to who ticks it, unless the page is kept discreet. */
function nameTasks() {
  for (const task of shown.querySelectorAll('[data-task]')) {
    const tick = task.querySelector('[data-task-done]');
    const label = task.querySelector('.wb-task__label')?.textContent;
    tick.setAttribute('aria-label', label === undefined ? tick.dataset.hiddenLabel : tick.dataset.shownLabel.replace('{label}', label));
  }
}

pane.addEventListener('wb:case-drawn', () => {
  drawHistory();
  nameTasks();
});

pane.addEventListener('wb:note-asked', () => {
  const note = shown.querySelector('[data-note-new] textarea');
  if (!note) return;
  showPart('tab-timeline');
  note.focus();
});

/** The colleagues told of the note being written. */
const told = (list) => [...list.querySelectorAll('[data-told-member]')].map((member) => member.dataset.toldMember);

function tellAlso(around) {
  const picked = around.querySelector('select');
  const list = around.querySelector('[data-told-members]');
  const choice = picked.selectedOptions[0];
  if (!choice.value || told(list).length >= Number(around.dataset.most)) return;
  const member = document.createElement('li');
  member.dataset.toldMember = choice.value;
  const remove = Object.assign(document.createElement('button'), { type: 'button', textContent: '×' });
  remove.dataset.does = 'tell-no-more';
  remove.setAttribute('aria-label', around.dataset.removes.replace('{name}', choice.textContent));
  member.append(choice.textContent, remove);
  list.append(member);
  list.hidden = false;
  choice.hidden = true;
  choice.disabled = true;
  picked.value = '';
  around.querySelector('.wb-told__add').hidden = told(list).length >= Number(around.dataset.most);
}

function tellNoMore(member) {
  const around = member.closest('[data-told]');
  const choice = [...around.querySelectorAll('option')].find((option) => option.value === member.dataset.toldMember);
  choice.hidden = false;
  choice.disabled = false;
  member.remove();
  around.querySelector('[data-told-members]').hidden = !told(around).length;
  around.querySelector('.wb-told__add').hidden = false;
}

/** The note being corrected, or as it reads. */
function correct(note, isCorrected) {
  note.querySelector('[data-note-read]').hidden = isCorrected;
  const corrected = note.querySelector('[data-note-corrected]');
  corrected.hidden = !isCorrected;
  if (isCorrected) corrected.querySelector('textarea').focus();
}

async function printCase() {
  const printed = caseShown();
  // Opened before the bot is asked: a browser blocks a window opened after a wait.
  const copy = window.open('', '_blank');
  if (!copy) return void notices.error(text.printBlocked);
  let answer;
  try {
    answer = await send('POST', `${address()}/export`);
  } catch (error) {
    copy.close();
    if (error.code === SIGN_IN_AGAIN) askToSignIn();
    else tellWhy(error, text.updateFailed);
    return;
  }
  const { item, exportedBy, exportedAt } = answer;
  const language = document.documentElement.lang || undefined;
  const when = (date) => new Date(date).toLocaleString(language);
  print(copy, {
    title: item.title,
    under: printed.dataset.printedUnder,
    summary: item.summary,
    notes: (item.notes ?? []).map((note) => ({ by: `${note.authorName} · ${when(note.createdAt)}`, content: note.content })),
    tasks: (item.tasks ?? []).map((task) => ({ label: task.label, isDone: Boolean(task.doneAt) })),
    documents: item.attachments ?? [],
    by: text.printedBy.replace('{name}', exportedBy).replace('{date}', when(exportedAt)),
  }, `${exportedBy} · ${when(exportedAt)}`, {
    summary: text.printedSummary,
    notes: text.printedNotes,
    tasks: text.printedTasks,
    documents: text.printedDocuments,
  }, text.printedCss);
  // The printing is in its history now.
  readAgain();
}

const STEPS = {
  print: printCase,
  'referent-give'() {
    const picked = shown.querySelector('#wb-network-referent').selectedOptions[0];
    if (!picked.value) return;
    write((address) => send('PUT', `${address}/network-referent`, { userId: picked.dataset.user, guildId: picked.dataset.guild }));
  },
  'referent-clear'() {
    write((address) => send('PUT', `${address}/network-referent`, { userId: null }));
  },
  'tell-also': (button) => tellAlso(button.closest('[data-told]')),
  'tell-no-more': (button) => tellNoMore(button.closest('[data-told-member]')),
  'fold-history'() {
    unfolded.groups.clear();
    drawHistory();
  },
  'note-original'(button) {
    const original = button.closest('[data-note-read]').querySelector('[data-note-original]');
    original.hidden = !original.hidden;
    button.setAttribute('aria-expanded', String(!original.hidden));
    button.textContent = original.hidden ? button.dataset.shows : button.dataset.hides;
  },
  'note-correct': (button) => correct(button.closest('[data-entry]'), true),
  'note-leave': (button) => correct(button.closest('[data-entry]'), false),
  'note-save'(button) {
    const note = button.closest('[data-entry]');
    const content = note.querySelector('[data-note-corrected] textarea').value.trim();
    if (!content) return;
    write((address) => send('PATCH', `${address}/notes/${encodeURIComponent(note.dataset.entry)}`, { content }), text.noteFailed);
  },
  'task-remove'(button) {
    const task = button.closest('[data-task]').dataset.task;
    write((address) => send('DELETE', `${address}/tasks/${encodeURIComponent(task)}`));
  },
  'plan-apply'() {
    const planId = shown.querySelector('#wb-task-plan').value;
    if (planId) write((address) => send('POST', `${address}/plan`, { planId }));
  },
  async 'document-remove'(button) {
    const held = button.closest('[data-document]').dataset.document;
    if (!await asks(text.documentRemoves, { tone: 'danger' })) return;
    write((address) => send('DELETE', `${address}/attachments/${encodeURIComponent(held)}`), text.documentFailed);
  },
};

pane.addEventListener('click', ({ target }) => {
  const step = target.closest('[data-does]');
  if (step && STEPS[step.dataset.does]) return void STEPS[step.dataset.does](step);
  const gives = target.closest('button[data-gives]');
  if (gives) return void change({ [gives.dataset.gives]: gives.dataset.value || null });
  const soon = target.closest('[data-review-in]');
  if (soon) return void change({ reviewAt: dayIn(Number(soon.dataset.reviewIn)) });
  const unfolds = target.closest('[data-unfolds]');
  if (unfolds) {
    unfolded.groups.add(unfolds.dataset.unfolds);
    return void drawHistory();
  }
  const history = target.closest('[data-history]');
  if (history) {
    notesOnly = history.dataset.history === 'notes';
    try {
      localStorage.setItem(NOTES_ONLY, notesOnly ? '1' : '0');
    } catch { /* Kept for this visit only. */ }
    drawHistory();
  }
});

pane.addEventListener('change', ({ target }) => {
  if (target.matches('select[data-gives]')) {
    // Picking nobody leaves the case as it is.
    if (target.value) change({ [target.dataset.gives]: target.value });
  } else if (target.matches('input[data-gives]')) {
    change({ [target.dataset.gives]: target.value || null });
  } else if (target.matches('[data-task-done]')) {
    const task = target.closest('[data-task]').dataset.task;
    write((address) => send('PATCH', `${address}/tasks/${encodeURIComponent(task)}`, { done: target.checked }))
      // Refused: the task stays as it was.
      .then((isWritten) => { if (!isWritten) target.checked = !target.checked; });
  }
});

/** What a form of the case sends, or nothing while it only holds spaces. */
const FORMS = {
  noteNew(form) {
    const content = form.elements.content.value.trim();
    // The bot's reason for refusing a note isn't told: only that it wasn't added.
    return content && [(address) => send('POST', `${address}/notes`, { content, notifyUserIds: told(form) }).catch(() => { throw new Error('note'); }), text.noteFailed];
  },
  reply(form) {
    const message = form.elements.message.value.trim();
    return message && [(address) => send('POST', `${address}/reporter-reply`, { message })];
  },
  taskNew(form) {
    const label = form.elements.label.value.trim();
    return label && [(address) => send('POST', `${address}/tasks`, { label, dueAt: form.elements.dueAt.value || null })];
  },
  documentNew(form) {
    return [(address) => send('POST', `${address}/attachments`, { label: form.elements.label.value.trim(), url: form.elements.url.value.trim() }), text.documentFailed];
  },
};

pane.addEventListener('submit', (event) => {
  const form = event.target;
  const sends = Object.keys(FORMS).find((name) => name in form.dataset);
  if (!sends) return;
  event.preventDefault();
  const sent = FORMS[sends](form);
  if (sent) write(...sent);
});
