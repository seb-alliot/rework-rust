// The directory of `components/staff/directory.html`: by pole or as one list,
// each member once or in every pole they are in, the poles folded. Kept for the
// next visit, as the Svelte dashboard keeps it.
const GROUPED = 'kotbo_staff_dir_grouped';
const ONCE = 'kotbo_staff_dir_once';
const FOLDED = 'kotbo_staff_dir_collapsed';

function folded() {
  try {
    const kept = JSON.parse(localStorage.getItem(FOLDED) ?? '[]');
    return Array.isArray(kept) ? kept.map(String) : [];
  } catch {
    return [];
  }
}

function dress(part) {
  const directory = part.querySelector('[data-directory]');
  const body = directory?.querySelector('tbody');
  if (!directory || !body) return;
  const rows = [...body.rows];
  // Each member once, in the order of the list.
  const single = rows.filter((row) => row.dataset.at && !row.matches('.staff-person--again'))
    .sort((one, other) => one.dataset.at - other.dataset.at);
  const hasPoles = directory.dataset.isFlat === undefined;
  const isSearched = directory.dataset.isSearched !== undefined;
  let wasGrouped = true;

  const show = () => {
    const isGrouped = hasPoles && localStorage.getItem(GROUPED) !== '0';
    directory.toggleAttribute('data-is-flat', !isGrouped);
    directory.toggleAttribute('data-is-once', localStorage.getItem(ONCE) === '1');
    if (isGrouped !== wasGrouped) body.replaceChildren(...(isGrouped ? rows : single));
    wasGrouped = isGrouped;
    // A search opens them all: a member folded away would seem missing.
    const closed = new Set(isSearched ? [] : folded());
    for (const row of rows) row.hidden = isGrouped && row.dataset.under.split(' ').some((id) => closed.has(id));
    for (const button of directory.querySelectorAll('[data-folds]')) {
      button.setAttribute('aria-expanded', String(!closed.has(button.dataset.folds)));
    }
  };

  const VIEWS = { flat: [GROUPED, '0'], poles: [GROUPED, '1'], once: [ONCE, '1'], every: [ONCE, '0'] };
  const AFTER = { flat: 'poles', poles: 'flat', once: 'every', every: 'once' };
  directory.addEventListener('click', ({ target }) => {
    const view = target.closest('[data-shows]')?.dataset.shows;
    const pole = target.closest('[data-folds]')?.dataset.folds;
    if (view) {
      localStorage.setItem(...VIEWS[view]);
      show();
      directory.querySelector(`[data-shows="${AFTER[view]}"]`).focus();
    } else if (pole) {
      const closed = folded();
      localStorage.setItem(FOLDED, JSON.stringify(closed.includes(pole) ? closed.filter((id) => id !== pole) : [...closed, pole]));
      show();
    }
  });
  show();
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => target.id === 'staff' && dress(target));
