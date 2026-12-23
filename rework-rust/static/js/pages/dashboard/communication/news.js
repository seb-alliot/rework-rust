// The page of the news: the list filtered as its search is typed, the article
// and the link of a category refused while they lack what the bot needs, and
// the article drawn as it will read while it is written.
import { notices } from 'kotbo/notices';

// The list.
const search = document.querySelector('[data-search]');
const category = document.querySelector('[data-category-filter]');
const rows = [...document.querySelectorAll('[data-articles] tbody tr')];

function filterRows() {
  const words = search.value.toLowerCase();
  let kept = 0;
  for (const row of rows) {
    const isKept = row.dataset.words.includes(words) && (!category.value || row.dataset.category === category.value);
    row.hidden = !isKept;
    kept += isKept;
  }
  const table = document.querySelector('[data-articles]');
  if (table) table.hidden = !kept;
  document.querySelector('[data-none]').hidden = kept > 0;
}
search?.addEventListener('input', filterRows);
category?.addEventListener('change', filterRows);

// A form says which of its fields the bot needs: none may be left blank.
const NEEDED = { 'nw-form': ['title', 'content'], 'nw-link-form': ['category', 'channelId'] };
for (const [id, names] of Object.entries(NEEDED)) {
  // Before the page's own listener, which would send it.
  document.getElementById(id)?.addEventListener('submit', (event) => {
    const form = event.currentTarget;
    if (names.every((name) => form.elements[name].value.trim())) return;
    event.preventDefault();
    event.stopPropagation();
    notices.error(form.dataset.needsBoth);
  });
}

// The link of a category is sent without the spaces around its names.
document.getElementById('nw-link-form')?.addEventListener('kotbo:write', ({ detail }) => {
  const [body] = detail.bodies;
  body.category = body.category.trim();
  const subcategory = (body.subcategory ?? '').trim();
  if (subcategory) body.subcategory = subcategory;
  else delete body.subcategory;
});

// The preview. Markdown is read as the public page reads it: titles, bold,
// italic, links, quotes and lists, on a text escaped first.
const ESCAPED = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
const escaped = (text) => text.replace(/[&<>"']/g, (sign) => ESCAPED[sign]);
const SAFE_ADDRESS = /^(?:https?:\/\/|mailto:|\/(?!\/))/i;

function safeAddress(address) {
  // eslint-disable-next-line no-control-regex -- control characters hide a scheme
  const candidate = address.replace(/[\u0000-\u0020\u007f]/g, '');
  return SAFE_ADDRESS.test(candidate) ? candidate : null;
}

const drawn = (text) => escaped(text)
  .replace(/^### (.*$)/gim, '<h5>$1</h5>')
  .replace(/^## (.*$)/gim, '<h4>$1</h4>')
  .replace(/^# (.*$)/gim, '<h3>$1</h3>')
  .replace(/\*\*(.*?)\*\*/g, '<strong>$1</strong>')
  .replace(/\*(.*?)\*/g, '<em>$1</em>')
  .replace(/\[(.*?)\]\((.*?)\)/g, (_, label, address) => {
    const href = safeAddress(address);
    return href ? `<a href="${href}" target="_blank" rel="noopener noreferrer">${label}</a>` : label;
  })
  .replace(/^> (.*$)/gim, '<blockquote>$1</blockquote>')
  .replace(/^- (.*$)/gim, '<li>$1</li>')
  .replace(/\n/g, '<br/>');

const form = document.getElementById('nw-form');
const preview = document.querySelector('[data-preview]');

function drawPreview() {
  const shown = (name) => preview.querySelector(`[data-shows="${name}"]`);
  const { title, summary, imageUrl, category: under, subcategory, content } = form.elements;
  shown('title').textContent = title.value || preview.dataset.noTitle;
  shown('category').textContent = under.value;
  for (const field of [subcategory, summary]) {
    shown(field.name).textContent = field.value;
    shown(field.name).hidden = !field.value;
  }
  const image = shown('imageUrl');
  image.hidden = !imageUrl.value;
  if (imageUrl.value) image.src = imageUrl.value;
  else image.removeAttribute('src');
  const text = shown('content');
  if (content.value) text.innerHTML = drawn(content.value);
  else text.replaceChildren(Object.assign(document.createElement('p'), { className: 'nw-preview__none', textContent: preview.dataset.noContent }));
}
if (form && preview) {
  form.addEventListener('input', drawPreview);
  drawPreview();
}
