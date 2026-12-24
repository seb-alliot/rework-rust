// The rankings of Analytics:
//   [data-top-mode]      shows its list as a table or as bars
//   [data-top-whole]     the whole list: searched by name, fifty rows a page
const PAGE = 50;

// On the document: the home page draws its rankings again.
document.addEventListener('click', ({ target }) => {
  const mode = target.closest('[data-top-mode]');
  if (!mode) return;
  const list = mode.closest('[data-top-list]');
  for (const other of list.querySelectorAll('[data-top-mode]')) other.setAttribute('aria-pressed', String(other === mode));
  for (const shown of list.querySelectorAll('[data-top-shown]')) {
    shown.hidden = shown.dataset.topShown !== mode.dataset.topMode;
  }
});

const dressed = new WeakSet();

function dress(whole) {
  if (dressed.has(whole)) return;
  dressed.add(whole);
  const rows = [...whole.querySelectorAll('.top-row')];
  const search = whole.querySelector('[data-top-search]');
  const none = whole.querySelector('[data-top-none]');
  const pager = whole.querySelector('[data-top-pager]');
  const at = whole.querySelector('[data-top-at]');
  let page = 1;

  const show = () => {
    const asked = search.value.trim().toLowerCase();
    const found = rows.filter((row) => row.dataset.name.includes(asked));
    const pages = Math.max(1, Math.ceil(found.length / PAGE));
    page = Math.min(page, pages);
    const shown = new Set(found.slice((page - 1) * PAGE, page * PAGE));
    for (const row of rows) row.hidden = !shown.has(row);
    none.hidden = found.length > 0;
    pager.hidden = pages < 2;
    at.textContent = `${page} / ${pages}`;
    pager.querySelector('[data-top-page="-1"]').disabled = page <= 1;
    pager.querySelector('[data-top-page="1"]').disabled = page >= pages;
  };

  search.addEventListener('input', () => {
    page = 1;
    show();
  });
  for (const button of pager.querySelectorAll('[data-top-page]')) {
    button.addEventListener('click', () => {
      page += Number(button.dataset.topPage);
      show();
    });
  }
  show();
}

const dressAll = (within) => within.querySelectorAll('[data-top-whole]').forEach(dress);
dressAll(document);
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
