// A page that shows something under way (`data-reloads-in="5"`, in seconds):
// opened again after a while, unless the member is writing in it, or has a dialog
// or a menu open. With `hx-get` and `hx-trigger="kotbo:due"` on it, htmx asks for
// its part of the page alone, unless a form there has edits.
import { isEdited } from 'kotbo/actions';
import { openAgain } from 'kotbo/show';

const SHOWN = '[data-reloads-in]';
/** Of the wait under way, 0 without one. */
let timer = 0;

function wait() {
  const shown = document.querySelector(SHOWN);
  if (!shown || timer) return;
  timer = setTimeout(() => {
    timer = 0;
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
    } else openAgain();
  }, Number(shown.dataset.reloadsIn) * 1000);
}
wait();
// A part drawn again may have one too.
document.addEventListener('kotbo:added', wait);
document.addEventListener('kotbo:leaves', () => {
  clearTimeout(timer);
  timer = 0;
});
