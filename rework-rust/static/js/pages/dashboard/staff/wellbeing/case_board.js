// The cases in columns: open, the steps the cell added, watched, closed. A
// card dragged to another column moves the case as its file would; in a step
// it keeps its status. The cell adds, renames and removes its steps. With the
// keyboard, the file of a case offers the same choices.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { ask, asked, boardCases, caseOf, change, showAs, showsBoard } from './case_list.js';
import { askWhyClosed, open, openedCase, pane, readAgain } from './open_case.js';

const VIEW = 'kotbo:wellbeing:view';

const board = document.getElementById('wb-board');
const both = document.getElementById('wb-cases');
const views = document.querySelector('.wb-views__switch');
const search = board.querySelector('[data-board-search]');
const tag = board.querySelector('[data-board-tag]');
const { api, updateFailed, removes, removesLabel } = board.dataset;
const mayWrite = 'mayWrite' in board.dataset;

let dragged = null;
let isBusy = false;

const columns = () => [...board.querySelectorAll('[data-column]')];
/** The steps of the cell, as the bot takes them. */
const stages = () => [...board.querySelectorAll('[data-stage-column]')].map((column) => ({ id: column.dataset.stageColumn, label: column.getAttribute('aria-label') }));
const tellWhy = (error) => notices.error((typeof error.reason === 'string' && error.reason) || updateFailed);

/** The column a case is in: its step if the cell still has it and the case isn't closed, else its status. */
function columnOf(row) {
  const { status, stage } = row.dataset;
  const step = status !== 'CLOSED' && stage && board.querySelector(`[data-stage-column="${CSS.escape(stage)}"]`);
  return step || board.querySelector(`[data-status-column="${CSS.escape(status)}"]`);
}

function card(row, isInStep) {
  const line = board.querySelector('template[data-card]').content.firstElementChild.cloneNode(true);
  const button = line.firstElementChild;
  button.dataset.card = row.dataset.case;
  button.classList.add(`wb-case--${row.dataset.severity.toLowerCase()}`);
  button.draggable = mayWrite;
  if (row.hasAttribute('aria-current')) button.setAttribute('aria-current', 'true');
  button.querySelector('.wb-card__title').textContent = row.querySelector('.wb-case__title').textContent;
  button.querySelector('.wb-card__about').textContent = row.querySelector('.wb-case__about').textContent;
  const marks = button.querySelector('.wb-card__marks');
  marks.append(row.querySelector('.wb-case__marks .badge').cloneNode(true));
  // In a step, the card says the status the case kept.
  if (isInStep) marks.append(row.querySelector('[data-status-badge] .badge').cloneNode(true));
  return line;
}

function draw() {
  for (const button of views.querySelectorAll('[data-view]')) button.setAttribute('aria-pressed', String((button.dataset.view === 'board') === showsBoard()));
  board.hidden = !showsBoard();
  both.toggleAttribute('data-board', showsBoard());
  if (!showsBoard()) return;
  const cases = boardCases();
  for (const column of columns()) {
    const held = cases.filter((row) => columnOf(row) === column);
    column.querySelector('[data-column-cases]').replaceChildren(...held.map((row) => card(row, 'stageColumn' in column.dataset)));
    column.querySelector('[data-column-count]').textContent = held.length;
    column.querySelector('[data-column-empty]').hidden = held.length > 0;
  }
}

/** One write at a time from the columns; a refusal is said with the bot's words. */
async function write(work) {
  if (isBusy) return;
  isBusy = true;
  try {
    await work();
  } catch (error) {
    tellWhy(error);
  } finally {
    isBusy = false;
  }
}

/** Changes a case, opened or not. */
const patch = (id, body) => write(async () => {
  const { item } = await send('PATCH', `${api}/cases/${encodeURIComponent(id)}`, body);
  if (id === openedCase()) readAgain();
  else change(id, item, board.querySelector(`[data-status-column="${CSS.escape(item.status)}"] .badge`).cloneNode(true));
});

/**
 * A step keeps the status, and opens a closed case again; a column of a status
 * takes the case out of its step, and closing asks why.
 */
function move(id, column) {
  const row = caseOf(id);
  if (!row || columnOf(row) === column) return;
  const { status, stage } = row.dataset;
  const { stageColumn, statusColumn } = column.dataset;
  if (stageColumn) return void patch(id, { stage: stageColumn, ...(status === 'CLOSED' ? { status: 'OPEN' } : {}) });
  if (statusColumn === 'CLOSED') return void askWhyClosed((closedReason) => patch(id, { status: 'CLOSED', closedReason }));
  patch(id, { ...(status === statusColumn ? {} : { status: statusColumn }), ...(stage ? { stage: null } : {}) });
}

/** Saves the steps; the page is read again, with the cases of a removed step back under their status. */
const saveStages = (kept) => write(async () => {
  await send('PUT', `${api}/board-columns`, { columns: kept });
  location.reload();
});

/** The name of a step being changed, or as it reads. */
function rename(column, isRenamed) {
  column.querySelector('[data-stage-renamed]').hidden = !isRenamed;
  column.querySelector('[data-column-name]').hidden = isRenamed;
  column.querySelector('.wb-column__tools').hidden = isRenamed;
  if (isRenamed) column.querySelector('[data-stage-renamed] input').focus();
}

/** The form of a new step, or the button that leads to it. */
function writeNew(isWritten) {
  const form = board.querySelector('[data-stage-new]');
  form.hidden = !isWritten;
  board.querySelector('[data-does="stage-new"]').hidden = isWritten;
  if (isWritten) form.elements.label.focus();
  else form.reset();
}

const STEPS = {
  'stage-rename': (button) => rename(button.closest('[data-column]'), true),
  async 'stage-remove'(button) {
    const removed = button.closest('[data-column]');
    const question = removes.replace('{name}', removed.getAttribute('aria-label'));
    if (!await asks(question, { confirmLabel: removesLabel, tone: 'danger' })) return;
    saveStages(stages().filter((stage) => stage.id !== removed.dataset.stageColumn));
  },
  'stage-new': () => writeNew(true),
  'stage-new-leave': () => writeNew(false),
};

views.addEventListener('click', ({ target }) => {
  const picked = target.closest('[data-view]');
  if (!picked) return;
  // The columns ask what the list asked.
  const { needle, tag: kept } = asked();
  search.value = needle;
  if (tag) tag.value = kept;
  showAs(picked.dataset.view);
});

board.addEventListener('click', ({ target }) => {
  const step = target.closest('[data-does]');
  if (step) return void STEPS[step.dataset.does]?.(step);
  const picked = target.closest('[data-card]');
  if (picked) open(picked.dataset.card);
});

board.addEventListener('submit', (event) => {
  event.preventDefault();
  const form = event.target;
  const label = form.elements.label.value.trim();
  if (!label) return;
  if ('stageNew' in form.dataset) return void saveStages([...stages(), { label }]);
  const renamed = form.closest('[data-column]').dataset.stageColumn;
  saveStages(stages().map((stage) => (stage.id === renamed ? { id: renamed, label } : stage)));
});

const askAgain = () => ask(search.value, tag?.value ?? '');
search.addEventListener('input', askAgain);
tag?.addEventListener('change', askAgain);

board.addEventListener('dragstart', (event) => {
  const picked = event.target.closest?.('[data-card]');
  if (!picked || !mayWrite) return;
  dragged = picked.dataset.card;
  event.dataTransfer.setData('text/plain', dragged);
});
const leaveColumns = () => {
  for (const column of columns()) column.removeAttribute('data-over');
};
board.addEventListener('dragend', () => {
  dragged = null;
  leaveColumns();
});
board.addEventListener('dragover', (event) => {
  const column = event.target.closest?.('[data-column]');
  if (!column || !dragged) return;
  event.preventDefault();
  if ('over' in column.dataset) return;
  leaveColumns();
  column.dataset.over = '';
});
board.addEventListener('dragleave', (event) => {
  const column = event.target.closest?.('[data-column]');
  if (column && !column.contains(event.relatedTarget)) column.removeAttribute('data-over');
});
board.addEventListener('drop', (event) => {
  const column = event.target.closest?.('[data-column]');
  const id = dragged;
  dragged = null;
  leaveColumns();
  if (!column || !id) return;
  event.preventDefault();
  move(id, column);
});

document.getElementById('wb-list').addEventListener('wb:drawn', draw);
pane.addEventListener('wb:case-picked', () => {
  for (const each of board.querySelectorAll('[data-card]')) {
    if (each.dataset.card === openedCase()) each.setAttribute('aria-current', 'true');
    else each.removeAttribute('aria-current');
  }
});

let stored = 'list';
try {
  stored = localStorage.getItem(VIEW) === 'board' ? 'board' : 'list';
} catch { /* No storage: the list, as on a first visit. */ }
showAs(stored);
