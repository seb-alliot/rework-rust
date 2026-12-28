// What the cell does in a case opened: who follows it and when it looks at it
// again, the referent of the network, the messages to who reported it, its
// notes, tasks and documents. What it writes is in the forms of the case; here is
// what stands around them.
import { onPage } from 'kotbo/page';
import { pane, showPart, shown } from './open_case.js';

const NOTES_ONLY = 'kotbo:wellbeing:notes-only';
/** As many things done in a row fold into one line of the history. */
const FOLDED_FROM = 3;

onPage('#wb-file', () => {
  let notesOnly = false;
  try {
    notesOnly = localStorage.getItem(NOTES_ONLY) === '1';
  } catch { /* No storage: the whole history, as on a first visit. */ }
  /** The folded lines the member opened, by case: reading it again keeps them open. */
  const unfolded = { of: null, groups: new Set() };

  const caseShown = () => shown.querySelector('[data-file]');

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
    const note = shown.querySelector('#wb-note-new textarea');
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
    const member = around.querySelector('[data-told-new]').content.firstElementChild.cloneNode(true);
    member.dataset.toldMember = choice.value;
    member.querySelector('input').value = choice.value;
    member.querySelector('span').textContent = choice.textContent;
    const remove = member.querySelector('button');
    remove.setAttribute('aria-label', remove.getAttribute('aria-label').replace('{name}', choice.textContent));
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

  const STEPS = {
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
  };

  pane.addEventListener('click', ({ target }) => {
    const step = target.closest('[data-does]');
    if (step && STEPS[step.dataset.does]) return void STEPS[step.dataset.does](step);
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

  // Picking nobody leaves the case as it is.
  pane.addEventListener('change', (event) => {
    if (event.target.matches('select[name="assigneeId"]') && !event.target.value) event.stopPropagation();
  });

  // A text of spaces isn't sent.
  pane.addEventListener('submit', (event) => {
    if (![...event.target.elements].some((field) => field.required && !field.value.trim())) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true });

  // Refused: the task stays as it was.
  for (const type of ['htmx:responseError', 'htmx:sendError']) {
    pane.addEventListener(type, ({ target }) => {
      if (target.matches('form') && target.querySelector('[data-task-done]')) target.reset();
    });
  }
});
