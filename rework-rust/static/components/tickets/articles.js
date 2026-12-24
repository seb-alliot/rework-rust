// `components/tickets/articles.html`: the keys of the search, and an article as Discord will
// show it while it is written.
import { markdownOf } from 'kotbo/markdown';

const { lang } = document.documentElement;
const form = document.querySelector('[data-article-search]');
if (form) {
  const search = form.elements.q;
  const clear = form.querySelector('[data-clears]');
  const key = form.querySelector('kbd');
  if (/Mac|iPhone|iPad/.test(navigator.platform)) key.textContent = '⌘ F';

  const follow = () => {
    clear.hidden = !search.value;
    key.hidden = Boolean(search.value);
  };
  function empty() {
    search.value = '';
    search.dispatchEvent(new Event('input', { bubbles: true }));
  }
  search.addEventListener('input', follow);
  clear.addEventListener('click', () => {
    empty();
    search.focus();
  });
  search.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      if (search.value) {
        event.preventDefault();
        event.stopPropagation();
        empty();
      } else search.blur();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      document.querySelector('[data-edits-article]')?.click();
    }
  });
  addEventListener('keydown', (event) => {
    const isShortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f';
    if (!isShortcut || document.activeElement === search || document.querySelector('dialog[open]')) return;
    event.preventDefault();
    search.focus();
    search.select();
  });
  document.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-resets-articles]')) return;
    if (form.elements.category) form.elements.category.value = '';
    empty();
  });
}

document.addEventListener('kotbo:added', ({ target }) => {
  const editor = target.querySelector('[data-article-editor]');
  if (!editor) return;
  const { title, content } = editor.elements;
  const count = editor.querySelector('[data-count]');
  const longest = Number(content.dataset.longest);
  const part = (name) => editor.querySelector(`[data-preview${name}]`);
  part('-time').textContent = new Date().toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' });
  const usual = title.labels[0].textContent.trim();

  function update() {
    // Both are needed, without counting their spaces.
    title.setCustomValidity(title.value.trim() ? '' : editor.dataset.required);
    const isOver = content.value.length > longest;
    const refused = isOver ? content.dataset.tooLong.replace('{max}', longest) : '';
    content.setCustomValidity(content.value.trim() ? refused : editor.dataset.required);
    count.textContent = count.dataset.count.replace('{count}', content.value.length.toLocaleString(lang)).replace('{max}', longest.toLocaleString(lang));
    count.classList.toggle('is-over', isOver);
    part('').replaceChildren(markdownOf(`**${title.value || usual}**\n\n${content.value || ' '}`));
  }
  editor.addEventListener('input', update);
  update();
});
