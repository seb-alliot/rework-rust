// Opens a modal from the button naming it, closes it from its cross or from
// around it. Escape and the focus are the browser's.
document.addEventListener('click', (event) => {
  const { target } = event;
  const opener = target.closest('[data-opens]');
  if (opener) document.getElementById(opener.dataset.opens)?.showModal();
  else if (target.closest('[data-closes]')) target.closest('dialog')?.close();
  else if (target.matches('dialog.modal') && isAround(target, event)) target.close();
});

/** The dialog's own area counts as around it when the click is outside its box. */
function isAround(dialog, { clientX, clientY }) {
  const box = dialog.getBoundingClientRect();
  return clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom;
}
