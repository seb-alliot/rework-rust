// A list of Analytics narrowed in the page: by what is written in its search
// box (`data-list-search`, read in each item's `data-name`) and by the group
// picked (`data-list-group` on a select, or buttons `data-list-picks`, read in
// `data-group`). `data-list-empty` shows when nothing is left.
const dressed = new WeakSet();

function dress(list) {
  if (dressed.has(list)) return;
  dressed.add(list);
  const items = [...list.querySelectorAll('[data-group], [data-name]')];
  const search = list.querySelector('[data-list-search]');
  const select = list.querySelector('[data-list-group]');
  const empty = list.querySelector('[data-list-empty]');
  let group = '';

  const apply = () => {
    const asked = search?.value.trim().toLowerCase() ?? '';
    let shown = 0;
    for (const item of items) {
      const kept = (!group || item.dataset.group === group) && (!asked || item.dataset.name.includes(asked));
      item.hidden = !kept;
      if (kept) shown += 1;
    }
    if (empty) empty.hidden = shown > 0;
  };

  search?.addEventListener('input', apply);
  select?.addEventListener('change', () => {
    group = select.value;
    apply();
  });
  for (const button of list.querySelectorAll('[data-list-picks]')) {
    button.addEventListener('click', () => {
      group = button.dataset.listPicks;
      for (const other of list.querySelectorAll('[data-list-picks]')) other.setAttribute('aria-pressed', String(other === button));
      apply();
    });
  }
}

const dressAll = (within) => within.querySelectorAll('[data-filtered-list]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
