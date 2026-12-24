// The simulator of the filters: what only the browser does, its report being drawn by
// the server (`_simulation_report.html`).
import { notices } from 'kotbo/notices';

// The days of the report are those of whoever reads it.
document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (target.id === 'sim-form') detail.parameters.tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
});

// Adds a passage of a message to the allowed words, then plays the rule again.
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-allows]');
  const form = document.getElementById('sim-form');
  const field = form?.elements.allowList;
  if (!button || !field) return;
  const { allows, says } = button.dataset;
  const allowed = field.value.split('\n').map((line) => line.trim().toLowerCase()).filter(Boolean);
  if (!allowed.includes(allows)) field.value = [...allowed, allows].join('\n');
  notices.info(says);
  form.requestSubmit();
});
