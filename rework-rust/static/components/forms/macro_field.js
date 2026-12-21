// The buttons of a `macro_field` write their word where the cursor is.
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-inserts]');
  const field = button?.closest('.macro-field').querySelector('textarea');
  if (!field) return;
  field.setRangeText(button.dataset.inserts, field.selectionStart, field.selectionEnd, 'end');
  field.dispatchEvent(new Event('input', { bubbles: true }));
  field.focus();
});
