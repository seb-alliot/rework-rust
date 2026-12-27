// The banner saying the bot doesn't answer or is blocked (`includes/bot_state.html`). htmx asks for
// it from time to time; also at once when an answer of the server says otherwise than
// the page (`X-Kotbo-Bot`, `src/base/bot/presence.rs`).
import { openAgain } from 'kotbo/show';

const place = document.querySelector('[data-bot-state]');

if (place) {
  // `silent`, `blocked` or nothing.
  const shown = () => place.querySelector('[data-cause]')?.dataset.cause ?? '';
  const ask = () => window.htmx?.trigger(place, 'kotbo:bot-changed');

  place.addEventListener('htmx:configRequest', ({ detail }) => { detail.parameters.shown = shown(); });
  // Nobody looks: asked again when the page is back.
  place.addEventListener('htmx:beforeRequest', (event) => { if (document.hidden) event.preventDefault(); });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) ask(); });

  // The scripts of the page would take these for those of its own forms, and say that
  // saving failed when this server is away.
  for (const type of ['confirm', 'configRequest', 'beforeRequest', 'afterRequest', 'beforeSwap', 'afterSwap', 'afterSettle', 'responseError', 'sendError']) {
    place.addEventListener(`htmx:${type}`, (event) => event.stopPropagation());
  }

  document.addEventListener('htmx:afterRequest', ({ detail: { xhr } }) => {
    if (xhr?.status && (xhr.getResponseHeader('X-Kotbo-Bot') ?? '') !== shown()) ask();
  });
  // Of `send_to_server.js`.
  document.addEventListener('kotbo:bot-silent', () => { if (!shown()) ask(); });

  // As the Svelte page: each part that failed meanwhile is read again.
  place.addEventListener('click', ({ target }) => { if (target.closest('[data-opens-page-again]')) openAgain(); });
}
