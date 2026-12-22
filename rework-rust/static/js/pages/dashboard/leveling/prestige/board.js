// The ranking of the prestige: `components/prestige/leaderboard.html`. Looks for a
// member as their name is written, and gives or takes points from their file.
import { show } from 'kotbo/live-parts';

const PATIENCE = 300;
const search = document.querySelector('.level-search');
let timer;

search?.addEventListener('input', () => {
  clearTimeout(timer);
  const name = search.elements.q.value.trim();
  // Back to the first page: the others may not exist for this name.
  timer = setTimeout(() => show(name ? `${search.action}?${new URLSearchParams({ q: name })}` : search.action), name ? PATIENCE : 0);
});
search?.addEventListener('submit', () => clearTimeout(timer));

// The two buttons send the form: each says whether it gives or takes.
document.addEventListener('submit', (event) => {
  if (event.target.matches('[data-adjusts]')) event.preventDefault();
});
document.addEventListener('kotbo:write', ({ target, detail }) => {
  const sign = Number(target.dataset?.sign);
  if (!sign) return;
  detail.bodies = detail.bodies.map(({ delta, reason }) => ({
    delta: Math.trunc(delta) * sign,
    ...(reason?.trim() && { reason: reason.trim() }),
  }));
}, true);
