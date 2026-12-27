// The servers of the member, in the window (`server_switcher.html`) and in the sheet of a
// phone (`phone_servers.html`): their search, their stars, and the server of a staff
// under its own.
/** The key of the Svelte dashboard: the stars stay in the browser. */
const FAVORITES_KEY = 'kotbo:favoriteGuilds';

const normalize = (text) => text.toLowerCase().trim();

function readFavorites() {
  try {
    const ids = JSON.parse(localStorage.getItem(FAVORITES_KEY));
    return Array.isArray(ids) ? ids.filter((id) => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

function toggleFavorite(id) {
  const favorites = readFavorites();
  const next = favorites.includes(id) ? favorites.filter((other) => other !== id) : [...favorites, id];
  try {
    localStorage.setItem(FAVORITES_KEY, JSON.stringify(next));
  } catch {
    // Storage refused: nothing is kept.
  }
}

function unfold(more, isOpen) {
  more.setAttribute('aria-expanded', String(isOpen));
  more.setAttribute('aria-label', isOpen ? more.dataset.hide : more.dataset.show);
  document.getElementById(more.getAttribute('aria-controls')).hidden = !isOpen;
}

/** Follows the list in `root`; what it returns draws it again, `onDrawn` runs after. */
export function serverList(root, onDrawn = () => {}) {
  const list = root.querySelector('[data-server-list]');
  const field = root.querySelector('[data-server-search]');
  const count = root.querySelector('[data-server-count]');
  const groups = [...list.children];

  /** Those with a star first, each half in its own order. */
  function draw() {
    const favorites = readFavorites();
    const isFavorite = ({ dataset }) => favorites.includes(dataset.serverGroup);
    list.append(...groups.filter(isFavorite), ...groups.filter((group) => !isFavorite(group)));

    const asked = normalize(field.value);
    let found = 0;
    for (const group of groups) {
      group.querySelector('[data-stars-server]').setAttribute('aria-pressed', String(isFavorite(group)));
      const isStaffFound = Boolean(asked) && normalize(group.dataset.staffName).includes(asked);
      group.hidden = !normalize(group.dataset.names).includes(asked) && !isStaffFound;
      found += !group.hidden;
      const more = group.querySelector('[data-unfolds-staff]');
      if (more) unfold(more, isStaffFound || group.dataset.unfolded === 'true');
    }
    count.textContent = count.dataset.serverCount.replace('{count}', found);
    root.querySelector('[data-no-server]').hidden = found > 0;
    onDrawn();
  }

  field.addEventListener('input', draw);
  list.addEventListener('click', ({ target }) => {
    const star = target.closest('[data-stars-server]');
    const more = target.closest('[data-unfolds-staff]');
    const group = target.closest('[data-server-group]');
    if (star) {
      toggleFavorite(group.dataset.serverGroup);
      draw();
      star.focus();
    } else if (more) {
      group.dataset.unfolded = String(more.getAttribute('aria-expanded') !== 'true');
      unfold(more, group.dataset.unfolded === 'true');
      onDrawn();
    }
  });
  draw();
  return draw;
}
