// On a phone, a table becomes a list of cards, a row each, whose cells say the title of
// their column; one without titles scrolls sideways. `data-on-phone="as-is"` on a table
// that has its own way. Styles: `phone_tables.css`.
const page = document.getElementById('main-content');
const phone = matchMedia('(max-width: 767px)');
const ACTIONS = 'button, a[role="button"], a.btn, input, select';

/** The title of each column, whatever the rows and columns its headers take. */
function columnTitles(table) {
  const titles = [];
  const takenRows = [];
  for (const row of table.tHead?.rows ?? []) {
    let column = 0;
    for (const header of row.cells) {
      while (takenRows[column] > 0) column += 1;
      const title = (header.getAttribute('aria-label') || header.textContent).replace(/\s+/g, ' ').trim();
      for (let left = header.colSpan; left > 0; left -= 1, column += 1) {
        if (title) titles[column] = title;
        takenRows[column] = header.rowSpan;
      }
    }
    takenRows.forEach((rows, index) => { takenRows[index] = Math.max(rows - 1, 0); });
  }
  return titles;
}

const columnsOf = (row) => [...row.cells].reduce((total, cell) => total + cell.colSpan, 0);

function labelRow(row, titles) {
  let column = 0;
  for (const cell of row.cells) {
    const isWhole = row.cells.length === 1 && cell.colSpan > 1;
    cell.dataset.label = isWhole ? '' : titles.slice(column, column + cell.colSpan).filter(Boolean).join(' · ');
    cell.classList.toggle('phone-cards__whole', isWhole);
    cell.classList.toggle('phone-cards__actions', !isWhole && cell.querySelector(ACTIONS) !== null);
    column += cell.colSpan;
  }
}

function arrange(table) {
  if (table.dataset.onPhone === 'as-is' || table.classList.contains('sr-only')) return;
  const titles = columnTitles(table);
  const rows = [...table.tBodies].flatMap((body) => [...body.rows]);
  if (table.tFoot) rows.push(...table.tFoot.rows);
  if (!rows.length) return;
  const isCards = titles.some(Boolean) && rows.every((row) => row.cells.length && columnsOf(row) <= titles.length);
  table.classList.toggle('phone-cards', isCards);
  table.classList.toggle('phone-scrolls', !isCards);
  if (isCards) rows.forEach((row) => labelRow(row, titles));
}

const arrangeAll = () => {
  if (phone.matches) page.querySelectorAll('table').forEach(arrange);
};

/** The tables a change of the page touched, or brought. */
function tablesOf(records) {
  const tables = new Set();
  for (const { target, addedNodes } of records) {
    const around = target.closest('table');
    if (around) tables.add(around);
    else for (const added of addedNodes) {
      if (added.matches?.('table')) tables.add(added);
      added.querySelectorAll?.('table').forEach((table) => tables.add(table));
    }
  }
  return tables;
}

if (page) {
  arrangeAll();
  phone.addEventListener('change', arrangeAll);
  new MutationObserver((records) => {
    if (phone.matches) tablesOf(records).forEach(arrange);
  }).observe(page, { childList: true, subtree: true });
}
