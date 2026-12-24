// The appeals tab, as `BanAppeals.svelte` runs it: the public link, what a decision
// on an appeal asks before it is sent, and what follows the settings as they are
// changed.
import { notices } from 'kotbo/notices';

// ── The public link ──
document.addEventListener('click', ({ target }) => {
  const copier = target.closest('[data-copies-path]');
  if (!copier) return;
  navigator.clipboard.writeText(`${location.origin}${copier.dataset.copiesPath}`).then(() => notices.success(copier.dataset.copied));
});

// ── One appeal ──
// On the window: before `swapped_forms.js` asks its question.
window.addEventListener('click', (event) => {
  const button = event.target.closest?.('[data-appeal] button[type="submit"]');
  if (!button) return;
  const box = button.closest('[data-appeal]');
  if (button.dataset.applies !== undefined) {
    // Only a sanction deleted can't come back from its verdict.
    const verdict = button.parentElement.querySelector('[data-outcome]').value;
    if (verdict === 'DELETED') button.dataset.confirms = box.dataset.deleteItem;
    else delete button.dataset.confirms;
  }
  const { needsReason } = button.dataset;
  if (!needsReason || box.querySelector('[data-decision-reason]').value.trim()) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  notices.error(needsReason);
}, { capture: true });

// ── The settings ──
function writeAddress(within) {
  const config = within.querySelector('#ba-config');
  if (!config) return;
  const url = `${location.origin}${config.dataset.public}`;
  for (const text of config.querySelectorAll('[data-with-url]')) text.textContent = text.dataset.withUrl.replaceAll('{url}', url);
}
writeAddress(document);
document.addEventListener('kotbo:added', ({ target }) => writeAddress(target));

// The cooldown and form of a kind show only while that kind may be appealed.
document.addEventListener('change', ({ target }) => {
  if (!target.matches('#ba-config [name="appealableTypes"]')) return;
  const more = target.closest('.ba-type')?.querySelector('[data-type-more]');
  if (more) more.hidden = !target.checked;
});
document.addEventListener('input', ({ target }) => {
  if (!target.matches('#ba-config [name="cooldownDays"]')) return;
  const label = target.form.querySelector('[data-cooldown-label]');
  const days = Number(target.value);
  label.textContent = (days > 1 ? label.dataset.other : label.dataset.one).replaceAll('{days}', days);
});
