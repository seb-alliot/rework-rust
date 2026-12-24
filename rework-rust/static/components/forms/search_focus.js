// The search of `components/forms/search_focus.html`: opened, it takes the
// filters and the results of the page, and puts them back once closed. They stay
// filtered: Enter only closes it.
const dialogOf = (form) => document.querySelector(`[data-search-of="${form}"]`);

/** What `dialog` took, and where each part goes back. */
const places = new Map();

/** Writes on the door of the search `form` what is searched. */
export function showSearched(form) {
  const door = document.querySelector(`[data-search-door="${form}"]`);
  const label = door.querySelector('span');
  const { value } = dialogOf(form).querySelector('input');
  label.textContent = value || label.dataset.empty;
  door.classList.toggle('is-empty', !value);
}

function open(dialog) {
  for (const slot of dialog.querySelectorAll('[data-takes]')) {
    const part = document.getElementById(slot.dataset.takes);
    const place = document.createComment(slot.dataset.takes);
    part.before(place);
    slot.append(part);
    places.set(slot, place);
  }
  dialog.showModal();
  // At once with the click: a phone opens its keyboard for nothing else.
  dialog.querySelector('input').focus({ preventScroll: true });
}

function dress(dialog) {
  if (dialog.dataset.isDressed !== undefined) return;
  dialog.dataset.isDressed = '';
  dialog.addEventListener('close', () => {
    for (const slot of dialog.querySelectorAll('[data-takes]')) {
      places.get(slot)?.replaceWith(...slot.childNodes);
      places.delete(slot);
    }
    showSearched(dialog.dataset.searchOf);
  });
  dialog.querySelector('[data-search-closes]').addEventListener('click', () => dialog.close());
  dialog.querySelector('input').addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    dialog.close();
  });
}
const dressAll = (within) => within.querySelectorAll('[data-search-of]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));

document.addEventListener('click', ({ target }) => {
  const door = target.closest('[data-search-door]');
  if (door) open(dialogOf(door.dataset.searchDoor));
});
