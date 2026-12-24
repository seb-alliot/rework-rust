// `components/planning/availability.html`: the hours are painted by dragging over them, all
// free or all taken as the first one becomes. They stay boxes to check with the keyboard.
let paints = null;

function paint(cell) {
  if (cell.checked === paints) return;
  cell.checked = paints;
  cell.dispatchEvent(new Event('change', { bubbles: true }));
}
const cellOf = ({ target }) => (target.matches?.('[data-availability] [name="cells"]') ? target : null);

document.addEventListener('pointerdown', (event) => {
  const cell = cellOf(event);
  if (!cell) return;
  paints = !cell.checked;
  paint(cell);
});
document.addEventListener('pointerover', (event) => {
  const cell = paints === null ? null : cellOf(event);
  if (cell) paint(cell);
});
document.addEventListener('pointerup', () => { paints = null; });
// Already painted: the click that follows would undo it. That of the keyboard has no `detail`.
document.addEventListener('click', (event) => {
  if (event.detail && cellOf(event)) event.preventDefault();
});

const saveOf = (form) => form.querySelector('button[type="submit"]');
document.addEventListener('change', (event) => {
  const cell = cellOf(event);
  if (cell) saveOf(cell.form).disabled = false;
});
document.addEventListener('kotbo:saved', ({ target }) => {
  // After htmx turned it on again.
  if (target.matches('[data-availability]')) target.addEventListener('htmx:afterRequest', () => { saveOf(target).disabled = true; }, { once: true });
});
