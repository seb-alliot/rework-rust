// Security > Multi-accounts (`pages/dashboard/security/double_accounts.html`):
// the direction of the sort, and the keeping of the messages offered once.

// A new sort starts in its own direction; the button turns the current one.
const filters = document.querySelector('.da-filters');
if (filters) {
  const dir = filters.elements.dir;
  filters.elements.sort.addEventListener('change', () => { dir.value = ''; dir.disabled = true; });
  filters.querySelector('[data-turns-to]')?.addEventListener('click', ({ currentTarget }) => {
    dir.value = currentTarget.dataset.turnsTo;
    filters.requestSubmit();
  });
}

// The smart detection reads the kept messages: offered once by server, as the
// page opens, until it is turned on or put off.
const offer = document.querySelector('[data-telemetry]');
const dialog = offer?.closest('dialog');
if (dialog) {
  const key = `dc_logging_prompt_dismissed_${offer.dataset.telemetry}`;
  const asked = () => { try { return localStorage.getItem(key); } catch { return '1'; } };
  if (!asked()) dialog.showModal();
  dialog.addEventListener('close', () => { try { localStorage.setItem(key, '1'); } catch { /* not kept */ } });
}
