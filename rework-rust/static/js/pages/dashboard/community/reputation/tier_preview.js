// The announcement of the highest tier with a role, as the tiers are edited.
import { markdownOf } from 'kotbo/markdown';

const box = document.querySelector('[data-tier-preview]');
const { locale, body, member } = JSON.parse(box.dataset.tierPreview);
const form = box.closest('form');
const written = box.querySelector('.discord-embed-preview__body');
const number = new Intl.NumberFormat(locale === 'fr' ? 'fr-FR' : 'en-US');

function draw() {
  const tiers = [...form.querySelectorAll('[data-row]')].map((row) => ({ threshold: Number(row.querySelector('[name="threshold"]').value), role: row.querySelector('[name="roleId"]') }));
  const [highest] = tiers.filter(({ role }) => role.value).sort((a, b) => b.threshold - a.threshold);
  box.hidden = !highest || !form.elements.announceChannelId.value;
  if (box.hidden) return;
  const values = { user: `@${member}`, role: highest.role.selectedOptions[0].textContent, threshold: number.format(highest.threshold) };
  written.replaceChildren(markdownOf(body.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole)));
}

for (const type of ['input', 'change']) form.addEventListener(type, draw);
draw();
