// `/support/{guild_id}` and `/support/track/{token}` (`pages/support.html`): what htmx
// leaves to do around the request of a visitor and their replies.
import { readMarkdown } from 'kotbo/markdown';
import { onPart } from 'kotbo/page';
import { reasonIn } from '../../shared/server/refused_reason.js';

onPart('[data-support-intro]', (intro) => readMarkdown(intro));

// `data-support-sends`: what to say when the server doesn't say why.
onPart('form[data-support-sends]', (form) => {
  const button = form.querySelector('[type="submit"]');
  const refusal = form.closest('[data-support]').querySelector('[data-support-refusal]');
  const refuse = (why) => {
    refusal.querySelector('.callout__text').textContent = why;
    refusal.hidden = !why;
  };
  form.addEventListener('htmx:beforeRequest', () => {
    refuse('');
    button.setAttribute('aria-busy', 'true');
  });
  form.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
    button.removeAttribute('aria-busy');
    if (!successful) refuse(reasonIn(xhr) || form.dataset.supportSends);
    else if (form.matches('[data-empties]')) form.reset();
  });
});

// Whole, with the address the visitor is at.
onPart('[data-support-link]', (link) => { link.textContent = new URL(link.textContent, location.origin).href; });

// The scripts of a part of the page start with it.
document.addEventListener('htmx:afterSettle', ({ target }) => target.dispatchEvent(new Event('kotbo:added', { bubbles: true })));
