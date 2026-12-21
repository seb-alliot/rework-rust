// A page that shows something under way (`data-reloads-in="5"`, in seconds):
// opened again after a while, unless the member is writing in it, or has a dialog
// or a menu open.
const WAIT = Number(document.querySelector('[data-reloads-in]').dataset.reloadsIn) * 1000;

setInterval(() => {
  const isBusy = document.activeElement?.matches('input, select, textarea') || document.querySelector('dialog[open], :popover-open');
  if (!document.hidden && !isBusy) location.reload();
}, WAIT);
