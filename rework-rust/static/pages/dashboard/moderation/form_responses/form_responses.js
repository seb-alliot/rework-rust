// The responses to a form: searched among those shown, and read in a dialog. htmx
// draws them again with the tabs, and adds the next ones.
function filter() {
  const search = document.getElementById('responses-search');
  if (!search) return;
  const list = document.getElementById('responses');
  const count = document.getElementById('responses-count');
  const exported = document.getElementById('responses-export');
  const asked = search.value.toLowerCase();
  let found = 0;
  for (const row of list.querySelector('[data-items]').children) {
    row.hidden = !row.dataset.words.includes(asked);
    if (!row.hidden) found += 1;
  }
  list.querySelector('.responses__table').hidden = !found;
  list.querySelector('.responses__none').hidden = Boolean(found);
  count.hidden = !found;
  count.textContent = list.dataset.countText.replace('{count}', found);
  document.querySelector('.tabs [aria-current] .tabs__count').textContent = found;
  const [everything] = exported.href.split('?');
  exported.href = asked ? `${everything}?q=${encodeURIComponent(search.value)}` : everything;
}

document.addEventListener('input', ({ target }) => {
  if (target.id === 'responses-search') filter();
});
document.addEventListener('kotbo:added', filter);
// The browser gives back what was searched.
filter();

document.addEventListener('click', ({ target }) => {
  const row = target.closest('#responses [data-items] > tr');
  if (!row) return;
  const content = document.getElementById('response-content');
  content.replaceChildren(row.querySelector('template').content.cloneNode(true));
  content.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  document.getElementById('response-detail').showModal();
});
