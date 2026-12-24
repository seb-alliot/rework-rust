// A board: lights up the matches of the player pointed at, and, on a phone, shows
// one round at a time. The boards drawn after the page loaded work too. A player
// named in the `data-lit` of a board stays lit when no other is pointed at;
// `kotbo:lit` says that it changed.
function light(board, id) {
  for (const place of board.querySelectorAll('.is-lit')) place.classList.remove('is-lit');
  if (id) for (const place of board.querySelectorAll(`[data-entrant="${CSS.escape(id)}"]`)) place.classList.add('is-lit');
}

document.addEventListener('pointerover', ({ target }) => {
  const board = target.closest?.('[data-board]');
  if (board) light(board, target.closest('[data-entrant]')?.dataset.entrant || board.dataset.lit);
});
document.addEventListener('pointerout', ({ target, relatedTarget }) => {
  const board = target.closest?.('[data-board]');
  if (board && !board.contains(relatedTarget)) light(board, board.dataset.lit);
});
document.addEventListener('kotbo:lit', () => {
  for (const board of document.querySelectorAll('[data-board]')) light(board, board.dataset.lit);
});

/** Shows the round at `step` from the one shown. */
function move(tree, step) {
  const rounds = [...tree.querySelectorAll('.tournament-tree__round')];
  const from = rounds.findIndex((round) => round.classList.contains('is-shown'));
  const shown = Math.min(Math.max(from + step, 0), rounds.length - 1);
  rounds.forEach((round, index) => round.classList.toggle('is-shown', index === shown));
  const nav = tree.querySelector('.tournament-tree__nav');
  if (!nav) return;
  nav.querySelector('p').textContent = `${rounds[shown].dataset.title} (${shown + 1}/${rounds.length})`;
  const [previous, next] = nav.querySelectorAll('[data-round]');
  previous.disabled = shown === 0;
  next.disabled = shown === rounds.length - 1;
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-round]');
  if (button) move(button.closest('[data-tree]'), Number(button.dataset.round));
});

/** To call again on a board added after the page loaded. */
const start = (root = document) => root.querySelectorAll('[data-tree]').forEach((tree) => move(tree, 0));
for (const type of ['kotbo:drawn', 'kotbo:replaced']) document.addEventListener(type, ({ target }) => start(target));
start();
