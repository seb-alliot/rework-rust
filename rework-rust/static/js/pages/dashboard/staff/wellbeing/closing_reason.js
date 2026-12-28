// Why a case is closed, asked before it is: of the one opened, or of a card dropped
// among those closed. The form goes out by htmx, to the address of the case.
import { onPage } from 'kotbo/page';

/** The dialog of the page shown. */
let closing;

/** Closing asks why first; leaving the question changes nothing. `address`: that of the case. */
export function askWhyClosed(address) {
  pickReason(closing.querySelector('[data-reason="RESOLVED"]'));
  closing.querySelector('[type="submit"]').setAttribute('formaction', `${address}/change`);
  closing.showModal();
}

function pickReason(picked) {
  for (const reason of closing.querySelectorAll('[data-reason]')) reason.setAttribute('aria-pressed', String(reason === picked));
  closing.querySelector('[name="closedReason"]').value = picked.dataset.reason;
}

onPage('#wb-close-case', (dialog) => {
  closing = dialog;
  closing.addEventListener('htmx:beforeRequest', () => closing.close());
  closing.addEventListener('click', ({ target }) => {
    const reason = target.closest('[data-reason]');
    if (reason) pickReason(reason);
  });
});
