// A page that shows something under way (`data-reloads-in="5"`, in seconds):
// opened again after a while, unless the member is writing in it, or has a dialog
// or a menu open. With `hx-get` and `hx-trigger="kotbo:due"` on it, htmx asks for
// its part of the page alone, unless a form there has edits.
import { isEdited } from 'kotbo/actions';

const SHOWN = '[data-reloads-in]';
let isWaiting = false;

function wait() {
  const shown = document.querySelector(SHOWN);
  if (!shown || isWaiting) return;
  isWaiting = true;
  setTimeout(() => {
    isWaiting = false;
    // It may have been drawn again meanwhile, or be over.
    const now = document.querySelector(SHOWN);
    if (!now) return;
    const isAlone = now.matches('[hx-get]');
    const isBusy = document.activeElement?.matches('input, select, textarea') || document.querySelector('dialog[open], :popover-open')
      || (isAlone && [...document.querySelectorAll('form[data-guards]')].some(isEdited));
    if (document.hidden || isBusy) wait();
    else if (isAlone) {
      now.dispatchEvent(new Event('kotbo:due'));
      wait();
    } else location.reload();
  }, Number(shown.dataset.reloadsIn) * 1000);
}
wait();
// A part drawn again may have one too.
document.addEventListener('kotbo:added', wait);
