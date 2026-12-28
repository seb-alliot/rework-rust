// An article of the rules, new or to change: one dialog, filled from the button
// that opens it, with what Discord will show of it.
import { markdownOf } from 'kotbo/markdown';
import { onPage } from 'kotbo/page';

onPage('#regulation-article', (dialog, signal) => {
  const form = dialog.querySelector('form');
  const heading = document.getElementById('regulation-article-title');
  const submit = form.querySelector('[type="submit"]');
  const preview = form.querySelector('.regulation-draft__preview');
  const [shownTitle, shownDescription] = ['title', 'body'].map((part) => preview.querySelector(`.discord-embed-preview__${part}`));
  const { title, description, emoji, enabled } = form.elements;
  const { api, titleNew, titleEdit, submitNew, submitEdit, needed } = form.dataset;

  function draw() {
    for (const field of [title, description]) field.setCustomValidity(field.value && !field.value.trim() ? needed : '');
    shownTitle.replaceChildren(markdownOf([emoji.value, title.value || preview.dataset.titleNone].filter(Boolean).join(' ')));
    shownDescription.replaceChildren(markdownOf(description.value || preview.dataset.descriptionNone));
  }

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-opens="regulation-article"]');
    if (!button) return;
    const article = JSON.parse(button.dataset.article ?? 'null');
    submit.formAction = `${api}/${article?.id ?? 'new'}`;
    heading.textContent = article ? titleEdit : titleNew;
    submit.textContent = article ? submitEdit : submitNew;
    title.value = article?.title ?? '';
    description.value = article?.description ?? '';
    emoji.value = article?.emoji ?? '';
    enabled.checked = article?.enabled ?? true;
    draw();
  }, { signal });
  form.addEventListener('input', draw);
  // Saved: the server says so.
  form.addEventListener('kotbo:says', () => dialog.close());
  // An article has one emoji: the one picked takes the place of the other.
  form.querySelector('.emoji-field__button').addEventListener('click', () => emoji.setSelectionRange(0, emoji.value.length));
});
