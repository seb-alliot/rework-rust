// The published menus: their titles and the emojis of their buttons, as Discord
// shows them.
import { markdownOf } from 'kotbo/markdown';

for (const shown of document.querySelectorAll('.rr-card [data-markdown], .rr-card .discord-embed-preview__title, .rr-card .discord-embed-preview__body, .rr-card .discord-button-message-preview__button')) {
  const isButton = shown.matches('.discord-button-message-preview__button');
  const drawn = markdownOf(shown.textContent);
  // A button holds one line.
  shown.replaceChildren(...(isButton ? drawn.firstChild?.childNodes ?? [] : [drawn]));
  shown.classList.add('discord-markdown');
}
