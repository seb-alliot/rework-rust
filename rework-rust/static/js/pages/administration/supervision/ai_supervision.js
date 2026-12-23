// `/admin/ai` (`pages/administration/ai_supervision.html`): the figures and the
// training are read again as they move, without the images; how many servers were
// sent is said.
import { notices } from 'kotbo/notices';
import { applyComputedStyles } from 'kotbo/styles';

const PARTS = [
  { only: 'figures', ids: ['ai-aegis', 'ai-vision'], every: 30_000 },
  { only: 'training', ids: ['ai-training'], every: 8_000 },
];
const said = document.querySelector('[data-supervision]').dataset;
const written = new Intl.NumberFormat(document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB');

/** Being answered, or opened further than the server draws it. */
const isInUse = (part) => part.ariaBusy === 'true' || part.contains(document.activeElement) || Boolean(part.querySelector('[data-shows-all][aria-expanded="true"]'));

async function refresh({ only, ids }) {
  if (document.hidden || document.querySelector('dialog[open]')) return;
  const address = new URL(location.href);
  address.searchParams.set('only', only);
  const response = await fetch(address);
  if (!response.ok) return;
  const page = new DOMParser().parseFromString(await response.text(), 'text/html');
  // Another period was picked meanwhile, or something is being asked.
  address.searchParams.delete('only');
  if (address.href !== new URL(location.href).href || document.querySelector('dialog[open]')) return;
  for (const id of ids) {
    const part = document.getElementById(id);
    const fresh = page.getElementById(id);
    if (!fresh || isInUse(part)) continue;
    part.replaceWith(fresh);
    applyComputedStyles(fresh);
    fresh.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  }
}

for (const part of PARTS) {
  // What can't be read now is read the next time.
  setInterval(() => refresh(part).catch(() => {}), part.every);
}

document.addEventListener('kotbo:written', ({ target, detail }) => {
  const started = target.closest?.('#ai-training') && detail.answer?.started;
  if (!started) return;
  if (started.length) notices.success(said.started.replace('{n}', written.format(started.length)));
  else notices.success(said.running);
});
