// `live_preview.html`: what Discord will show, written again at each answer.
import { markdownOf } from 'kotbo/markdown';

/** Writes `text` in `element` as Discord shows it, emojis of a server included. */
export function writeAsDiscord(element, text) {
  element.replaceChildren(markdownOf(text));
  element.classList.add('discord-markdown');
}

function mention(name) {
  return Object.assign(document.createElement('b'), { className: 'onboarding-embed__mention', textContent: `@${name}` });
}

function fieldOf({ name, value, role }) {
  const field = document.createElement('div');
  const [term, detail] = ['dt', 'dd'].map((tag) => document.createElement(tag));
  writeAsDiscord(term, name);
  if (role) detail.append(mention(role));
  else writeAsDiscord(detail, value);
  field.append(term, detail);
  return field;
}

/** `fields`: `{ name, value }`, or `{ name, role }` for the name of a role. What isn't
 * given stays as it is, but for the text and the fields. */
export function drawPreview(root, { channel, color, title, text = '', fields = [], note }) {
  const preview = root.querySelector('[data-live-preview]');
  const part = (selector) => preview.querySelector(selector);
  preview.querySelector('.discord-embed-preview').style.setProperty('--embed-color', color);
  if (channel) part('.discord-message-preview__channel').textContent = channel;
  if (title) part('.discord-embed-preview__title').textContent = title;
  if (text) writeAsDiscord(part('[data-embed-text]'), text);
  else part('[data-embed-text]').replaceChildren();
  part('[data-embed-fields]').replaceChildren(...fields.map(fieldOf));
  if (note) part('[data-preview-note]').textContent = note;
}
