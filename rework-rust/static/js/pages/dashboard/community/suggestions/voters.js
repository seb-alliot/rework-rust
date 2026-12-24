// The dialog of who voted: htmx asks for its lists as it opens.
const dialogNow = () => document.getElementById('suggestion-voters');
const listNow = () => document.getElementById('suggestion-voters-list');

function note(said) {
  const line = dialogNow().querySelector('[data-part="note"]');
  line.textContent = said ? line.dataset[said] : '';
  line.hidden = !said;
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-shows-voters]');
  if (!button) return;
  dialogNow().querySelector('[data-part="of"]').textContent = button.dataset.of;
  listNow().replaceChildren();
  note('loading');
  dialogNow().showModal();
});
document.addEventListener('htmx:afterSwap', ({ target }) => {
  if (target.id === 'suggestion-voters-list') note('');
});
// Said in the dialog, instead of the usual notice.
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, (event) => {
    if (!event.target.closest?.('[data-shows-voters]')) return;
    event.stopImmediatePropagation();
    note('failed');
  }, { capture: true });
}
