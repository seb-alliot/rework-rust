// The rights of the roles and the MCP keys, in `form[data-rights]`: one row for a
// holder in a section. Its `ruled` box says it has a rule, which isn't the same as
// one that grants nothing. The page may be drawn again by htmx.
const boxesOf = (row) => [...row.querySelectorAll('[name="granted"]')];
const ruledIn = (row) => row.querySelector('[name="ruled"]');

function show(row) {
  row.querySelector('[data-granted]').textContent = boxesOf(row).filter((box) => box.checked).length;
}

document.addEventListener('change', ({ target }) => {
  const row = target.closest('form[data-rights] [data-rule]');
  if (!row) return;
  ruledIn(row).checked = true;
  show(row);
});

// Taken away in the form only: it is saved with the rest.
document.addEventListener('click', (event) => {
  const row = event.target.closest('form[data-rights] [name="removed"]')?.closest('[data-rule]');
  if (!row) return;
  event.preventDefault();
  for (const box of [ruledIn(row), ...boxesOf(row)]) box.checked = false;
  show(row);
  boxesOf(row)[0].focus();
});

// The rights of the role shown, given to those that are ticked.
function name(copy) {
  const button = copy.querySelector('[data-copies]');
  const count = copy.querySelectorAll('input:checked').length;
  button.textContent = button.dataset.copies.replace('{count}', count);
  button.dataset.confirms = `${button.textContent} ?`;
  button.disabled = count === 0;
}
const nameIn = (part) => part.querySelectorAll('.management-copy').forEach(name);
document.addEventListener('change', ({ target }) => {
  const copy = target.closest('.management-copy');
  if (copy) name(copy);
});
document.addEventListener('kotbo:added', ({ target }) => nameIn(target));
nameIn(document);
