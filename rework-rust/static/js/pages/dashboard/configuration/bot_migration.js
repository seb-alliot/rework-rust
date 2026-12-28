// `pages/dashboard/configuration/_bot_migration_content.html`: the count on the
// button that applies the ticked proposals, and the one that fills the settings.

// ── What is ticked and picked ───────────────────────────────────────────────

/** Nothing ticked, nothing to apply; nothing picked, nothing to fill. */
function show() {
  const apply = document.querySelector('#bot-migration [data-applies]');
  if (apply) {
    const ticked = document.querySelectorAll('#mg-apply input[name="keys"]:checked').length;
    apply.querySelector('span').textContent = ticked > 0 ? apply.dataset.countLabel.replace('{count}', ticked) : apply.dataset.label;
    apply.disabled = ticked === 0;
  }
  const save = document.querySelector('[data-assigns]');
  if (save) save.disabled = ![...save.form.querySelectorAll('select')].some(({ value }) => value);
}
show();
document.addEventListener('change', ({ target }) => { if (target.closest('#bot-migration')) show(); });
document.addEventListener('kotbo:added', show);
