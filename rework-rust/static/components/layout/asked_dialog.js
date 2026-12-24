// `components/layout/asked_dialog.html`: opens the dialog htmx just put there.
// Htmx tells of what it filled, not of what it put in it.
document.addEventListener('kotbo:added', ({ target }) => {
  const dialog = target.matches('#asked-dialog') ? target.querySelector(':scope > dialog') : target;
  if (!dialog?.matches('#asked-dialog > dialog:first-of-type') || dialog.open) return;
  const { parentElement } = dialog;
  dialog.addEventListener('close', (event) => {
    // Not when a dialog in it closes, nor once another one took its place.
    if (event.target === dialog && dialog.isConnected) parentElement.replaceChildren();
  });
  dialog.showModal();
});
document.addEventListener('kotbo:saved', ({ target }) => {
  if (target.matches('#asked-dialog form[data-closes-saved]')) target.closest('dialog').close();
});
