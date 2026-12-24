// The menu that closes the welcome thread, as Discord will show it: its embed,
// then a button for each choice or a list of them, following both forms as
// they are typed. The forms are drawn again as they are saved: they are looked for
// each time.
import { markdownOf } from 'kotbo/markdown';

const byId = (id) => document.getElementById(id);
const FORMS = ['welcome-thread-settings', 'welcome-thread-pages'];
/** As many buttons in a row as Discord takes. */
const ROW = 5;

function made(tag, className, ...content) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  element.append(...content);
  return element;
}

/** An emoji of a server as its image, any other as it is written. */
function emojiOf(written) {
  const [, animated, name, id] = written.trim().match(/^<(a?):(\w+):(\d+)>$/) ?? [];
  if (!id) return written.trim();
  return Object.assign(made('img', 'welcome-menu-emoji'), { alt: name, src: `https://cdn.discordapp.com/emojis/${id}.${animated ? 'gif' : 'webp'}?size=48` });
}

function choices(pages, texts) {
  const rows = [...pages.querySelectorAll('[data-row]')].map((row) => {
    const field = (name) => row.querySelector(`[name$="_${name}"]`).value.trim();
    return { label: field('label'), emoji: field('emoji'), summary: field('summary'), kind: row.querySelector('[data-field="actionType"]:checked')?.value };
  });
  return rows.length ? rows : [{ label: texts.announcements_thread_example, emoji: '', summary: '', kind: 'EMBED' }];
}

function button({ label, emoji, kind }, texts) {
  const tone = kind === 'ROLE' ? ' discord-button-message-preview__button--success' : '';
  const shown = made('span', `discord-button-message-preview__button${tone}`);
  if (emoji) shown.append(emojiOf(emoji), ' ');
  shown.append(label || texts.announcements_thread_nameless_page);
  if (kind === 'LINK') shown.append(' ↗');
  return shown;
}

function option({ label, emoji, summary }, texts) {
  const said = made('span', '', made('b', '', label || texts.announcements_thread_nameless_page));
  if (summary) said.append(made('small', '', summary));
  return made('li', '', ...(emoji ? [emojiOf(emoji)] : []), said);
}

function show(image, address) {
  const isShown = /^https?:\/\//.test(address.trim());
  if (isShown && image.getAttribute('src') !== address.trim()) image.src = address.trim();
  image.hidden = !isShown;
}

function draw() {
  const preview = byId('welcome-menu-preview');
  if (!preview) return;
  const [settings, pages] = FORMS.map(byId);
  const part = (name) => preview.querySelector(`[data-part="${name}"]`);
  const words = JSON.parse(preview.dataset.words);
  const texts = JSON.parse(preview.dataset.texts);
  const filled = (text) => words.reduce((said, [word, value]) => said.replaceAll(`{${word}}`, value), text);
  const typed = (name) => settings.elements[name].value;
  part('title').replaceChildren(markdownOf(filled(typed('embedTitle')) || texts.announcements_thread_embed_title_fallback));
  part('description').replaceChildren(markdownOf(filled(typed('embedDescription')) || texts.announcements_thread_embed_desc_fallback));
  part('embed').style.setProperty('--embed-color', typed('embedColor') || preview.dataset.usualColor);
  show(part('thumbnail'), typed('embedThumbnailUrl'));
  show(part('image'), typed('embedImageUrl'));
  const all = choices(pages, texts);
  const isList = typed('menuStyle') === 'select';
  const rows = [];
  for (let at = 0; !isList && at < all.length; at += ROW) rows.push(made('div', 'discord-button-message-preview__row', ...all.slice(at, at + ROW).map((each) => button(each, texts))));
  part('buttons').replaceChildren(...rows);
  part('select').hidden = !isList;
  part('placeholder').textContent = typed('menuPlaceholder') || texts.announcements_thread_placeholder_default;
  part('options').replaceChildren(...all.map((each) => option(each, texts)));
}

document.addEventListener('error', ({ target }) => {
  if (target.matches?.('#welcome-menu-preview :is([data-part="thumbnail"], [data-part="image"])')) target.hidden = true;
}, true);
for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target }) => {
    if (FORMS.includes(target.closest('form')?.id)) draw();
  });
}
document.addEventListener('kotbo:added', draw);
draw();
