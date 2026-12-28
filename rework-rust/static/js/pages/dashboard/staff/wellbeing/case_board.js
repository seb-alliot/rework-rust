// The cases in columns: open, the steps the cell added, watched, closed. A
// card dragged to another column moves the case as its file would; in a step
// it keeps its status. The cell adds, renames and removes its steps. With the
// keyboard, the file of a case offers the same choices.
import { onPage } from 'kotbo/page';
import { ask, asked, boardCases, caseOf, change, refresh, showAs, showsBoard } from './case_list.js';
import { askWhyClosed } from './closing_reason.js';
import { open, openedCase, pane, readAgain } from './open_case.js';

const VIEW = 'kotbo:wellbeing:view';

onPage('#wb-board', (board, signal) => {
  const both = document.getElementById('wb-cases');
  const views = document.querySelector('.wb-views__switch');
  const search = board.querySelector('[data-board-search]');
  const tag = board.querySelector('[data-board-tag]');
  const { here } = board.dataset;
  const moves = document.getElementById('wb-board-move');
  const mayWrite = 'mayWrite' in board.dataset;

  let dragged = null;

  const columns = () => [...board.querySelectorAll('[data-column]')];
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

  /** Changes a case, opened or not. */
  function patch(id, body) {
    moves.querySelector('[data-changes]').replaceChildren(...Object.entries(body).map(([name, value]) => Object.assign(document.createElement('input'), { type: 'hidden', name, value })));
    const sends = moves.querySelector('button');
    sends.setAttribute('formaction', `${here}/cases/${encodeURIComponent(id)}/change`);
    sends.click();
  }

  // Said by the server after each write on a case. One that isn't opened isn't read
  // again: it would be written down as an opening.
  document.addEventListener('wb:case-changed', ({ detail }) => {
    if (detail.id === openedCase()) readAgain();
    else change(detail.id, detail, board.querySelector(`[data-status-column="${CSS.escape(detail.status)}"] .badge`).cloneNode(true));
  }, { signal });

  // The columns were drawn again; the cases of a step taken away are back under their status.
  document.addEventListener('wb:steps-changed', refresh, { signal });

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
    if (statusColumn === 'CLOSED') return void askWhyClosed(`${here}/cases/${encodeURIComponent(id)}`);
    patch(id, { ...(status === statusColumn ? {} : { status: statusColumn }), ...(stage ? { stage: '' } : {}) });
  }

  /** The name of a step being changed, or as it reads. */
  function rename(column, isRenamed) {
    column.querySelector('[data-stage-renamed]').hidden = !isRenamed;
    column.querySelector('[data-column-name]').hidden = isRenamed;
    column.querySelector('.wb-column__tools').hidden = isRenamed;
    if (isRenamed) column.querySelector('[data-stage-renamed] [name="label"]').focus();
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

  // A name of spaces isn't sent.
  board.addEventListener('submit', (event) => {
    const label = event.target.elements.label;
    if (!label || label.value.trim()) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true });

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
  board.addEventListener('kotbo:added', draw);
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
});
