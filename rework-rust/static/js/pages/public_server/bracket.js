// The page of a tournament: following an entrant. The choice stays in this
// browser, tournament by tournament; `[data-follow]` holds the id of the
// tournament and, in `data-ahead`, what comes next for each of them. Their
// matches stay lit on the board: `board.js` reads `data-lit`.
const kept = (id) => `kotbo:tournament-follow:${id}`;
/** For a browser that keeps nothing: the time of the visit. */
let followed;

function read(id) {
  if (followed === undefined) {
    try {
      followed = localStorage.getItem(kept(id)) ?? '';
    } catch {
      followed = '';
    }
  }
  return followed;
}

function follow(id, entrant) {
  followed = entrant;
  try {
    if (entrant) localStorage.setItem(kept(id), entrant);
    else localStorage.removeItem(kept(id));
  } catch {
    // The choice stays on the page.
  }
}

function draw() {
  const zone = document.querySelector('[data-follow]');
  for (const board of document.querySelectorAll('[data-board]')) board.dataset.lit = zone ? followed ?? '' : '';
  document.dispatchEvent(new Event('kotbo:lit'));
  if (!zone) return;
  const lines = JSON.parse(zone.dataset.ahead)[followed] ?? [];
  const list = zone.querySelector('ul');
  list.replaceChildren(...lines.map((line) => Object.assign(document.createElement('li'), { textContent: line })));
  list.hidden = !lines.length;
}

function start() {
  const zone = document.querySelector('[data-follow]');
  if (zone) {
    const select = zone.querySelector('select');
    const id = read(zone.dataset.follow);
    // Someone who left the tournament isn't followed any more.
    if ([...select.options].some(({ value }) => value === id)) select.value = id;
  }
  draw();
}
start();

document.addEventListener('change', ({ target }) => {
  const zone = target.closest('[data-follow]');
  if (!zone) return;
  follow(zone.dataset.follow, target.value);
  draw();
});
document.addEventListener('kotbo:replaced', () => {
  document.dispatchEvent(new Event('kotbo:drawn'));
  start();
});
