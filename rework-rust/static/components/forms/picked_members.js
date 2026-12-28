// The members of `picked_members.html`: the one found is added to them.
function start(box) {
  const list = box.querySelector('ul');
  const search = box.querySelector('[data-member-search]');
  const most = Number(box.dataset.most) || Infinity;
  const kept = () => [...list.querySelectorAll('input')];
  const changed = () => {
    if (search) search.hidden = kept().length >= most;
    list.dispatchEvent(new Event('input', { bubbles: true }));
  };

  search?.addEventListener('change', ({ target }) => {
    if (target.type !== 'hidden' || !target.value) return;
    if (!kept().some(({ value }) => value === target.value)) {
      const name = search.querySelector('input').value;
      const row = box.querySelector('template').content.cloneNode(true);
      const drops = row.querySelector('[data-drops]');
      row.querySelector('input').value = target.value;
      row.querySelector('span').textContent = name;
      drops.setAttribute('aria-label', drops.dataset.label.replace('{name}', () => name));
      list.append(row);
    }
    search.dispatchEvent(new Event('kotbo:clear'));
    changed();
  });
  list.addEventListener('click', ({ target }) => {
    const drops = target.closest('[data-drops]');
    if (!drops) return;
    drops.closest('li').remove();
    changed();
  });
  if (search) search.hidden = kept().length >= most;
}

const started = new WeakSet();
function startAll(within) {
  for (const box of within.querySelectorAll('div[data-picks-members]')) {
    if (started.has(box)) continue;
    started.add(box);
    start(box);
  }
}
startAll(document);
// A part drawn again by the server.
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
