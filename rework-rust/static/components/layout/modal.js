// Opens a modal from the button naming it, closes it from its cross or from
// around it. Escape and the focus are the browser's.
//   <dialog data-closes-to="…">  opens with the page, whose address becomes this
//                                one once it is closed; or as htmx puts it in the page
//   <a href="…" data-closes>     closes it too, and opens its address without script
document.addEventListener('click', (event) => {
  const { target } = event;
  const opener = target.closest('[data-opens]');
  if (opener) document.getElementById(opener.dataset.opens)?.showModal();
  else if (target.closest('[data-closes]')) {
    if (target.closest('a[data-closes]')) event.preventDefault();
    target.closest('dialog')?.close();
  }
  else if (target.matches('dialog.modal') && isAround(target, event)) target.close();
});

function openThoseOf(part) {
  for (const dialog of part.querySelectorAll('dialog[data-closes-to]')) {
    if (dialog.open) continue;
    dialog.showModal();
    dialog.addEventListener('close', () => history.replaceState(null, '', dialog.dataset.closesTo));
  }
}
openThoseOf(document);
document.addEventListener('htmx:afterSettle', ({ target }) => openThoseOf(target));
document.addEventListener('kotbo:shown', () => openThoseOf(document));

/** The dialog's own area counts as around it when the click is outside its box. */
function isAround(dialog, { clientX, clientY }) {
  const box = dialog.getBoundingClientRect();
  return clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom;
}
