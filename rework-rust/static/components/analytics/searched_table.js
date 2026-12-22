// The tables of Analytics that are searched by name, when they have a search
// box, and sorted by the column whose heading is picked, the largest first.
for (const table of document.querySelectorAll('[data-searched-table]')) {
  const body = table.querySelector('tbody');
  const rows = [...body.rows];
  const search = table.querySelector('[data-table-search]');

  search?.addEventListener('input', () => {
    const asked = search.value.trim().toLowerCase();
    for (const row of rows) row.hidden = !row.dataset.name.includes(asked);
  });

  for (const button of table.querySelectorAll('[data-table-sort]')) {
    button.addEventListener('click', () => {
      const key = button.dataset.tableSort;
      for (const head of table.querySelectorAll('th[aria-sort]')) head.removeAttribute('aria-sort');
      button.closest('th').setAttribute('aria-sort', 'descending');
      const sorted = [...rows].sort((a, b) => Number(b.dataset[key]) - Number(a.dataset[key]));
      body.append(...sorted);
    });
  }
}
