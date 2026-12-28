// The lotteries unfolded in the history stay so when the list is drawn again, and the one
// a link leads to is unfolded.
const unfolded = new Set();
let followed = '';
document.addEventListener('kotbo:leaves', () => {
  unfolded.clear();
  followed = '';
});

document.addEventListener('toggle', ({ target }) => {
  if (!target.matches('.lottery-history > details') || !target.isConnected) return;
  if (target.open) unfolded.add(target.id);
  else unfolded.delete(target.id);
}, { capture: true });

function unfold() {
  if (location.hash !== followed) {
    followed = location.hash;
    unfolded.add(followed.slice(1));
  }
  for (const id of unfolded) {
    const past = document.getElementById(id);
    if (past?.matches('details')) past.open = true;
  }
}
unfold();
document.addEventListener('kotbo:replaced', unfold);
