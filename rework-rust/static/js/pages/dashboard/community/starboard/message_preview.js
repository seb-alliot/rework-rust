// The message as it will be on Discord, as the settings are edited: a score just
// over the threshold, the first emoji, and the votes against if they count.
import { markdownOf } from 'kotbo/markdown';

const CUSTOM = /^\d{15,25}$/;
const DOWN = 1;

const box = document.querySelector('[data-message-preview]');
const form = box.closest('form');
const { embedColor } = form.elements;
// The tiers have fields of that name too.
const threshold = document.getElementById('threshold');
const footer = box.querySelector('.discord-embed-preview__footer');
let last = Number(threshold.defaultValue);

function draw() {
  if (threshold.validity.valid) last = Number(threshold.value);
  const [emoji = ''] = [...form.querySelectorAll('[name="upvoteEmojis"]')].map(({ value }) => value);
  const hasDownvotes = Boolean(form.querySelector('[name="downvoteEmojis"]'));
  const up = last + 2;
  // One of the server's isn't drawn in a text.
  const shown = emoji && !CUSTOM.test(emoji) ? `${emoji} ` : '';
  box.querySelector('.discord-embed-preview__content').replaceChildren(markdownOf(`${shown}**${up - (hasDownvotes ? DOWN : 0)}** | #${box.dataset.channel}`));
  footer.textContent = box.dataset.footer.replace('{up}', up).replace('{down}', DOWN);
  footer.hidden = !hasDownvotes;
  box.querySelector('.discord-embed-preview').style.setProperty('--embed-color', embedColor.value);
}

for (const type of ['input', 'change']) form.addEventListener(type, draw);
draw();
