// The published menus: their titles and the emojis of their buttons, as Discord
// shows them.
import { markdownOf } from 'kotbo/markdown';

const DRAWN = '.rr-card :is([data-markdown], .discord-embed-preview__title, .discord-embed-preview__body, .discord-button-message-preview__button)';

function draw(shown) {
  const isButton = shown.matches('.discord-button-message-preview__button');
  const drawn = markdownOf(shown.textContent);
  // A button holds one line.
  shown.replaceChildren(...(isButton ? drawn.firstChild?.childNodes ?? [] : [drawn]));
  shown.classList.add('discord-markdown');
}
document.querySelectorAll(DRAWN).forEach(draw);
document.addEventListener('kotbo:replaced', ({ target }) => {
  // A row added to the form draws no card again.
  if (target.querySelector('.rr')) target.querySelectorAll(DRAWN).forEach(draw);
});
