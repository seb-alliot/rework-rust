// Security > Multi-accounts (`pages/dashboard/security/_double_accounts.html`): the
// direction of the sort, and the keeping of the messages offered once. The part is
// drawn again by its forms: nothing is kept from it.

// A new sort starts in its own direction. Before the form is sent by the same change.
document.addEventListener('change', ({ target }) => {
  if (target.matches('.da-filters [name="sort"]')) target.form.elements.dir.disabled = true;
}, { capture: true });

// The smart detection reads the kept messages: offered once by server, as the
// page opens, until it is turned on or put off.
const offerIn = (dialog) => dialog?.querySelector('[data-telemetry]');
const keyOf = (offer) => `dc_logging_prompt_dismissed_${offer.dataset.telemetry}`;
const wasAsked = (offer) => { try { return localStorage.getItem(keyOf(offer)); } catch { return '1'; } };

document.addEventListener('close', ({ target }) => {
  const offer = offerIn(target);
  if (offer) try { localStorage.setItem(keyOf(offer), '1'); } catch { /* not kept */ }
}, { capture: true });

const dialog = document.getElementById('da-telemetry');
if (dialog && !wasAsked(offerIn(dialog))) dialog.showModal();
