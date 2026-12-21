// Opens a modal from the button naming it, closes it from its cross or from
// around it. Escape and the focus are the browser's.
//   <dialog data-closes-to="…">  opens with the page, whose address becomes this
//                                one once it is closed
document.addEventListener('click', (event) => {
  const { target } = event;
  const opener = target.closest('[data-opens]');
  if (opener) document.getElementById(opener.dataset.opens)?.showModal();
  else if (target.closest('[data-closes]')) target.closest('dialog')?.close();
  else if (target.matches('dialog.modal') && isAround(target, event)) target.close();
});

for (const dialog of document.querySelectorAll('dialog[data-closes-to]')) {
  dialog.showModal();
  dialog.addEventListener('close', () => history.replaceState(null, '', dialog.dataset.closesTo));
}

/** The dialog's own area counts as around it when the click is outside its box. */
function isAround(dialog, { clientX, clientY }) {
  const box = dialog.getBoundingClientRect();
  return clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom;
}
