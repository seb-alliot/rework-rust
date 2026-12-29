// Following an event: `pages/dashboard/moderation/event_control.html`. htmx sends
// its forms and `live_parts.js` reads it again when the event changes; this follows
// what the members do, copies the link of a tournament, opens a match from the
// keyboard, and follows the sets written in its dialog. `board_image.js` exports the
// board.
//   data-read-often     the event isn't over: read again every few seconds
//   data-keeps-scroll   a list that stays where it was scrolled once drawn again
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';
import { every, onPage } from 'kotbo/page';

const panel = () => document.querySelector('.tournament-panel');
const said = () => JSON.parse(panel()?.dataset.said ?? '{}');
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

document.addEventListener('kotbo:image-failed', () => notices.error(said().tn_export_failed));

async function copyLink() {
  try {
    await navigator.clipboard.writeText(location.origin + panel().dataset.public);
    notices.success(said().tn_link_copied);
  } catch {
    notices.error(said().tn_link_copy_failed);
  }
}

// ── What the members do ──────────────────────────────────────────────────────

// The server doesn't tell of what they do on Discord.
const OFTEN = 3000;

/** The page is asked for already, or something is open or being filled in. */
const isBusy = () => document.hidden
  || Boolean(document.querySelector('#event-control[aria-busy], #event-control [aria-busy], dialog[open], [popover]:popover-open'))
  || Boolean(document.activeElement?.matches('#event-control :is(input, select, textarea)'));

onPage('#event-control', (_, signal) => {
  every(OFTEN, () => {
    if (document.querySelector('[data-read-often]') && !isBusy()) show(location.href, { isAsked: false });
  }, signal);
});

const scrolled = new Map();
document.addEventListener('scroll', ({ target }) => {
  if (target.matches?.('[data-keeps-scroll]')) scrolled.set(target.closest('[id]').id, target.scrollTop);
}, { capture: true, passive: true });
document.addEventListener('kotbo:added', ({ target }) => {
  const list = target.querySelector?.('[data-keeps-scroll]');
  if (list && scrolled.has(target.id)) list.scrollTop = scrolled.get(target.id);
});

// ── The sets of a match ──────────────────────────────────────────────────────

const setsOf = (form) => {
  const fields = [...form.querySelectorAll('.tournament-sets input')];
  return fields.filter((_, place) => place % 2 === 0).map((first, place) => [first, fields[place * 2 + 1]]);
};

/** Numbers the sets again and counts those each side won. */
function showSets() {
  const form = document.getElementById('tournament-match-form');
  if (!form?.querySelector('.tournament-sets')) return;
  const texts = said();
  const { bestOf, first: one, second: other } = form.dataset;
  const names = form.querySelectorAll('[data-set-name]');
  const sets = setsOf(form);
  const won = [0, 0];
  sets.forEach(([first, second], place) => {
    const n = place + 1;
    names[place].textContent = filled(texts.tn_set_n, { n });
    first.setAttribute('aria-label', filled(texts.tn_set_score_aria, { n, name: one }));
    second.setAttribute('aria-label', filled(texts.tn_set_score_aria, { n, name: other }));
    if (Number(first.value) > Number(second.value)) won[0] += 1;
    if (Number(second.value) > Number(first.value)) won[1] += 1;
  });
  form.querySelector('[data-match-sets-won]').textContent = filled(texts.tn_sets_won, { a: won[0], b: won[1] });
  const add = form.querySelector('[data-adds-set]');
  add.disabled = sets.length >= Number(bestOf);
  add.title = add.disabled ? filled(texts.tn_max_sets, { bestOf }) : '';
}

document.addEventListener('click', ({ target }) => {
  if (target.closest('.tournament-panel [data-copies-link]')) return copyLink();
  const remove = target.closest('[data-removes-set]');
  if (!remove) return;
  // Its name and its two scores are just before it.
  for (let cell = 0; cell < 3; cell += 1) remove.previousElementSibling.remove();
  remove.remove();
  showSets();
});
document.addEventListener('input', ({ target }) => {
  if (target.closest('.tournament-sets')) showSets();
});
document.addEventListener('kotbo:added', showSets);

document.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter' && event.key !== ' ') return;
  const match = event.target.closest?.('.tournament-board__match');
  if (!match) return;
  event.preventDefault();
  match.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
});
