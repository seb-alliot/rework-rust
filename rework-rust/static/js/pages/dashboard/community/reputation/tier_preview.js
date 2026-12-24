// The announcement of the highest tier with a role, as the tiers are edited.
import { markdownOf } from 'kotbo/markdown';

function draw(form) {
  const box = form.querySelector('[data-tier-preview]');
  if (!box) return;
  const { locale, body, member } = JSON.parse(box.dataset.tierPreview);
  const number = new Intl.NumberFormat(locale === 'fr' ? 'fr-FR' : 'en-US');
  const tiers = [...form.querySelectorAll('[data-row]')].map((row) => ({ threshold: Number(row.querySelector('[name$="_threshold"]').value), role: row.querySelector('[name$="_role"]') }));
  const [highest] = tiers.filter(({ role }) => role.value).sort((a, b) => b.threshold - a.threshold);
  box.hidden = !highest || !form.elements.announceChannelId.value;
  if (box.hidden) return;
  const values = { user: `@${member}`, role: highest.role.selectedOptions[0].textContent, threshold: number.format(highest.threshold) };
  box.querySelector('.discord-embed-preview__body').replaceChildren(markdownOf(body.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole)));
}

const drawAll = (within) => within.querySelectorAll('form:has([data-tier-preview])').forEach(draw);
for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    const form = target.closest('form:has([data-tier-preview])');
    if (form) draw(form);
  });
}
document.addEventListener('kotbo:added', ({ target }) => drawAll(target));
drawAll(document);
