// The responses to a form: searched among those shown, and read in a dialog.
const search = document.getElementById('responses-search');
const list = document.getElementById('responses');
const rows = list.querySelector('[data-items]');
const count = document.getElementById('responses-count');
const tab = document.querySelector('.tabs [aria-current] .tabs__count');
const exported = document.getElementById('responses-export');
const everything = exported.href;
const dialog = document.getElementById('response-detail');

function filter() {
  const asked = search.value.toLowerCase();
  let found = 0;
  for (const row of rows.children) {
    row.hidden = !row.dataset.words.includes(asked);
    if (!row.hidden) found += 1;
  }
  list.querySelector('.responses__table').hidden = !found;
  list.querySelector('.responses__none').hidden = Boolean(found);
  count.hidden = !found;
  count.textContent = list.dataset.countText.replace('{count}', found);
  tab.textContent = found;
  exported.href = asked ? `${everything}?q=${encodeURIComponent(search.value)}` : everything;
}
search.addEventListener('input', filter);
// More of them were added.
new MutationObserver(filter).observe(rows, { childList: true });
// The browser gives back what was searched.
filter();

rows.addEventListener('click', ({ target }) => {
  const row = target.closest('tr');
  if (!row) return;
  document.getElementById('response-content').replaceChildren(row.querySelector('template').content.cloneNode(true));
  dialog.showModal();
});
