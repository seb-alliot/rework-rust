// The report of a sanction, written in its dossier, here and in the file of a member:
// the articles it names, its proofs, and what has to be there before htmx sends it. What
// adds a proof is in `report_form/`.
import { onPart } from 'kotbo/page';
import { followRules } from './report_form/rules.js';
import { followLinks, webLinks } from './report_form/proofs.js';
import './report_form/discord_messages.js';

onPart('#sc-report-form', (form) => {
  form.addEventListener('change', ({ target }) => target.matches('input[data-rule]') && followRules(form));
  followRules(form);
  followLinks(form);

  form.addEventListener('submit', (event) => {
    followRules(form);
    followLinks(form);
    const duration = form.elements.sanctionDurationLabel;
    duration.setCustomValidity(duration.value.trim() ? '' : duration.dataset.message);
    if (!form.reportValidity()) {
      event.preventDefault();
      event.stopImmediatePropagation();
    }
    // Before htmx, which listens to the form too.
  }, { capture: true });
  form.addEventListener('htmx:configRequest', ({ target, detail }) => {
    if (target !== form) return;
    // As the browser reads it: the field has no time zone.
    detail.parameters.incidentAt = new Date(form.elements.incidentAt.value).toISOString();
    detail.parameters.evidenceLinks = webLinks(form).join('\n');
  });
});
