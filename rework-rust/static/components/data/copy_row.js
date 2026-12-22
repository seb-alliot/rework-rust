// `components/data/copy_row.html`: copies the value, and says so for two seconds.
document.addEventListener('click', async ({ target }) => {
  const button = target.closest('.copy-row [data-copies]');
  if (!button) return;
  await navigator.clipboard.writeText(button.dataset.copies).catch(() => {});
  const label = button.querySelector('span');
  const use = button.querySelector('use');
  button.dataset.label ??= label.textContent;
  button.dataset.icon ??= use.getAttribute('href');
  label.textContent = button.dataset.copied || button.closest('[data-copied]')?.dataset.copied || button.dataset.label;
  use.setAttribute('href', button.dataset.icon.replace(/#.*$/, '#check'));
  clearTimeout(button.copying);
  button.copying = setTimeout(() => {
    label.textContent = button.dataset.label;
    use.setAttribute('href', button.dataset.icon);
  }, 2000);
});

/** Writes `value` in the row: in its code, and in what its button copies. */
export function fillCopyRow(row, value) {
  row.querySelector('.copy-row__value').textContent = value;
  row.querySelector('[data-copies]').dataset.copies = value;
}
