// The message of an arrival, a departure or a boost: a ready one to start
// from, and the message as Discord will show it, its words replaced like the
// bot does.
import { markdownOf } from 'kotbo/markdown';

const preview = document.querySelector('[data-message-preview]');
const form = preview.closest('form');
const part = (name) => preview.querySelector(`[data-part="${name}"]`);
const words = JSON.parse(preview.dataset.words);
const message = form.elements[preview.dataset.message];
const [card, image] = [part('card'), part('image')];

function draw() {
  const said = words.reduce((said, [word, value]) => said.replaceAll(`{${word}}`, value), message.value);
  part('text').replaceChildren(markdownOf(said));
  if (!card) return;
  card.hidden = !form.elements[preview.dataset.imageSwitch].checked;
  const address = form.elements[preview.dataset.image].value.trim();
  const isShown = /^https?:\/\//.test(address);
  if (isShown && image.getAttribute('src') !== address) image.src = address;
  image.hidden = !isShown;
}

image?.addEventListener('error', () => { image.hidden = true; });
form.addEventListener('input', draw);
form.addEventListener('change', draw);
draw();

const opener = form.querySelector('[data-opens-presets]');
const presets = document.getElementById(opener.getAttribute('aria-controls'));

function open(isOpen) {
  presets.hidden = !isOpen;
  opener.setAttribute('aria-expanded', String(isOpen));
}

opener.addEventListener('click', () => open(presets.hidden));
presets.addEventListener('click', ({ target }) => {
  const picked = target.closest('[data-preset]');
  if (!picked) return;
  message.value = picked.dataset.preset;
  message.dispatchEvent(new Event('input', { bubbles: true }));
  open(false);
});
