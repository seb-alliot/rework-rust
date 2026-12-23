// Following an event: `pages/dashboard/moderation/event_control.html`. What it
// shows is read again by `live_parts.js` when the event changes; this goes with
// what was written to another tab, leaves a quiz that ended, and runs a
// tournament: its link copied, a seed swapped as it is picked, and the dialog of
// a match filled from the board. `board_image.js` exports that board.
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';

const panel = () => document.querySelector('.tournament-panel');
const said = () => JSON.parse(panel()?.dataset.said ?? '{}');
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

// Before `live_parts.js` reads the same page again.
document.addEventListener('kotbo:written', (event) => {
  const { target, detail } = event;
  if (!target.closest?.('[data-live-part]')) return;
  const leavesTo = detail.answer?.status === 'completed' && target.dataset.leavesTo;
  if (!leavesTo && !detail.goesTo) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  if (leavesTo) location.assign(leavesTo);
  else show(detail.goesTo, { isAsked: false });
}, true);

document.addEventListener('change', ({ target }) => {
  if (target.value && target.closest('form[data-swaps-seeds]')) target.form.requestSubmit();
});

// --- Its public page ---------------------------------------------------------

document.addEventListener('kotbo:image-failed', () => notices.error(said().tn_export_failed));

async function copyLink() {
  try {
    await navigator.clipboard.writeText(location.origin + panel().dataset.public);
    notices.success(said().tn_link_copied);
  } catch {
    notices.error(said().tn_link_copy_failed);
  }
}

// --- The score of a match ----------------------------------------------------

const dialog = document.getElementById('tournament-match');
const form = document.getElementById('tournament-match-form');
/** The match the dialog is about. */
let scored;

const setRows = () => {
  const fields = [...dialog.querySelectorAll('.tournament-sets input')];
  return fields.filter((_, place) => place % 2 === 0).map((first, place) => [first, fields[place * 2 + 1]]);
};
const setsGiven = () => setRows().map((row) => row.map((field) => Number(field.value)));

/** Numbers the sets again and counts those each side won. */
function showSets() {
  const texts = said();
  const rows = setRows();
  const names = [...dialog.querySelectorAll('.tournament-sets [data-set-name]')];
  rows.forEach(([first, second], place) => {
    const n = place + 1;
    names[place].textContent = filled(texts.tn_set_n, { n });
    first.setAttribute('aria-label', filled(texts.tn_set_score_aria, { n, name: scored.first }));
    second.setAttribute('aria-label', filled(texts.tn_set_score_aria, { n, name: scored.second }));
  });
  const won = setsGiven().reduce(([a, b], [x, y]) => [a + (x > y ? 1 : 0), b + (y > x ? 1 : 0)], [0, 0]);
  dialog.querySelector('[data-match-sets-won]').textContent = filled(texts.tn_sets_won, { a: won[0], b: won[1] });
  const add = dialog.querySelector('[data-adds-set]');
  add.disabled = rows.length >= scored.bestOf;
  add.title = add.disabled ? filled(texts.tn_max_sets, { bestOf: scored.bestOf }) : '';
}

function addSet([first, second] = [0, 0]) {
  const row = dialog.querySelector('template[data-set-row]').content.cloneNode(true);
  const [one, other] = row.querySelectorAll('input');
  one.value = first;
  other.value = second;
  const remove = row.querySelector('[data-removes-set]');
  remove.setAttribute('aria-label', said().tn_remove_set);
  remove.title = said().tn_remove_set;
  dialog.querySelector('.tournament-sets').append(row);
}

function openMatch(match) {
  scored = match;
  const texts = said();
  const need = Math.floor(match.bestOf / 2) + 1;
  const address = `${panel().dataset.matches}/${encodeURIComponent(match.stage)}/${match.round}/${match.position}`;
  const hasSets = panel().dataset.setDetail !== undefined;
  document.getElementById('tournament-match-title').textContent = filled(texts.tn_match_title, match);
  dialog.querySelector('[data-match-subtitle]').textContent = filled(texts.tn_match_subtitle, { bestOf: match.bestOf, need });
  for (const name of dialog.querySelectorAll('[data-match-first]')) name.textContent = match.first;
  for (const name of dialog.querySelectorAll('[data-match-second]')) name.textContent = match.second;
  dialog.querySelector('[data-match-sets]').hidden = !hasSets;
  dialog.querySelector('[data-match-scores]').hidden = hasSets;
  // Four cells by set, after the four of the names.
  const cells = dialog.querySelector('.tournament-sets');
  while (cells.children.length > 4) cells.lastElementChild.remove();
  if (hasSets) {
    for (const set of (match.sets?.length ? match.sets : [[0, 0]])) addSet(set);
    showSets();
  } else {
    for (const [name, score] of [['score1', match.score1], ['score2', match.score2]]) {
      form.elements[name].value = score;
      form.elements[name].max = need;
    }
    dialog.querySelector('[data-match-hint]').textContent = filled(texts.tn_score_hint, { need });
  }
  form.dataset.writes = `PUT ${address}`;
  const clear = dialog.querySelector('[data-clears-match]');
  clear.dataset.writes = `DELETE ${address}`;
  clear.hidden = !match.isPlayed;
  dialog.showModal();
}

const matchOf = (target) => target.closest?.('.tournament-board__match');

document.addEventListener('click', ({ target }) => {
  if (matchOf(target)) return openMatch(JSON.parse(matchOf(target).dataset.match));
  if (target.closest('[data-copies-link]')) return copyLink();
  if (target.closest('[data-adds-set]')) {
    addSet();
    return showSets();
  }
  const remove = target.closest('[data-removes-set]');
  if (remove) {
    // Its name and its two scores are just before it.
    for (let cell = 0; cell < 3; cell += 1) remove.previousElementSibling.remove();
    remove.remove();
    showSets();
  }
});

document.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter' && event.key !== ' ') return;
  const match = matchOf(event.target);
  if (!match) return;
  event.preventDefault();
  openMatch(JSON.parse(match.dataset.match));
});

dialog?.addEventListener('input', () => {
  if (!dialog.querySelector('[data-match-sets]').hidden) showSets();
});

// The scores as the bot reads them: numbers, or the sets one by one.
form?.addEventListener('kotbo:write', ({ detail }) => {
  const sets = !dialog.querySelector('[data-match-sets]').hidden;
  detail.bodies[0] = sets
    ? { sets: setsGiven() }
    : { score1: Number(form.elements.score1.value), score2: Number(form.elements.score2.value) };
});
