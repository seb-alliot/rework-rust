// The message of an arrival, a departure or a boost: a ready one to start
// from, and the message as Discord will show it, its words replaced like the
// bot does. The tabs change in place: nothing is kept from one to the other.
import { markdownOf } from 'kotbo/markdown';
import { paintCard } from './card_drawing.js';

const previewOf = (form) => form?.querySelector('[data-message-preview][data-words]');

function draw(form) {
  const preview = previewOf(form);
  if (!preview) return;
  const part = (name) => preview.querySelector(`[data-part="${name}"]`);
  const words = JSON.parse(preview.dataset.words);
  const message = form.elements[preview.dataset.message];
  const said = words.reduce((said, [word, value]) => said.replaceAll(`{${word}}`, value), message.value);
  part('text').replaceChildren(markdownOf(said));
  const card = part('card');
  card.hidden = !form.elements[preview.dataset.imageSwitch].checked;
  if (!card.hidden) paintCard(card, form);
}

const drawIn = (within) => draw(previewOf(within)?.closest('form'));

for (const type of ['input', 'change']) document.addEventListener(type, ({ target }) => draw(target.closest('form')));
document.addEventListener('kotbo:added', ({ target }) => drawIn(target));
drawIn(document);

function open(opener, isOpen) {
  document.getElementById(opener.getAttribute('aria-controls')).hidden = !isOpen;
  opener.setAttribute('aria-expanded', String(isOpen));
}

document.addEventListener('click', ({ target }) => {
  const opener = target.closest('[data-opens-presets]');
  if (opener) open(opener, opener.getAttribute('aria-expanded') !== 'true');
  const picked = target.closest('.welcome-presets [data-preset]');
  if (!picked) return;
  const form = picked.closest('form');
  const message = form.elements[previewOf(form).dataset.message];
  message.value = picked.dataset.preset;
  message.dispatchEvent(new Event('input', { bubbles: true }));
  open(form.querySelector('[data-opens-presets]'), false);
});
