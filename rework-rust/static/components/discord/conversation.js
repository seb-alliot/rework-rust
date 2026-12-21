// The conversations of `components/discord/conversation.html`: their texts read
// as Markdown, and their images that fail leave the letter or the name under
// them. Those put in the page later are read once `kotbo:replaced` comes.
import { readMarkdown } from 'kotbo/markdown';

function read(root) {
  for (const text of root.querySelectorAll('[data-discord-markdown]:not(.discord-markdown)')) readMarkdown(text);
}

document.addEventListener('error', ({ target }) => {
  if (target instanceof HTMLImageElement && target.closest('.discord-conversation')) target.hidden = true;
}, true);
document.addEventListener('kotbo:replaced', ({ target }) => read(target));
read(document);
