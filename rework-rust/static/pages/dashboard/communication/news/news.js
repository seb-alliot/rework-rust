// The page of the news: the list filtered as its search is typed, the article
// and the link of a category refused while they lack what the bot needs, and
// the article drawn as it will read while it is written.
import { notices } from 'kotbo/notices';

// The list. What it is filtered by stays while it is drawn again.
const asked = { words: '', category: '' };
document.addEventListener('kotbo:leaves', () => { Object.assign(asked, { words: '', category: '' }); });

function filterRows() {
  const none = document.querySelector('.nw-list [data-none]');
  if (!none) return;
  const table = document.querySelector('[data-articles]');
  const words = asked.words.toLowerCase();
  let kept = 0;
  for (const row of table?.querySelectorAll('tbody tr') ?? []) {
    const isKept = row.dataset.words.includes(words) && (!asked.category || row.dataset.category === asked.category);
    row.hidden = !isKept;
    kept += isKept;
  }
  if (table) table.hidden = !kept;
  none.hidden = kept > 0;
}

function showList() {
  const search = document.querySelector('.nw-list [data-search]');
  if (!search) return;
  search.value = asked.words;
  document.querySelector('[data-category-filter]').value = asked.category;
  filterRows();
}
document.addEventListener('input', ({ target }) => {
  if (!target.matches('.nw-list [data-search]')) return;
  asked.words = target.value;
  filterRows();
});
document.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-category-filter]')) return;
  asked.category = target.value;
  filterRows();
});

// A form names the fields the bot needs: none may be left blank. Heard before htmx,
// which would send it.
document.addEventListener('submit', (event) => {
  const form = event.target;
  if (!form.dataset.needs || form.dataset.needs.split(' ').every((name) => form.elements[name].value.trim())) return;
  event.preventDefault();
  event.stopPropagation();
  notices.error(form.dataset.needsBoth);
}, { capture: true });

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

function drawPreview() {
  const form = document.getElementById('nw-form');
  const preview = document.querySelector('[data-preview]');
  if (!form || !preview) return;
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

document.addEventListener('input', ({ target }) => { if (target.form?.id === 'nw-form') drawPreview(); });

function show() {
  showList();
  drawPreview();
}
document.addEventListener('kotbo:added', show);
show();
