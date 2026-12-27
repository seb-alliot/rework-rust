// The macros of the tickets: what a macro and the signature will look like on
// Discord as they are written, the count of the characters and the order the
// actions run in.
import { markdownOf } from 'kotbo/markdown';

const lang = document.documentElement.lang || 'fr';
const now = new Date().toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' });

/** `{user}` and the others as a member will read them. */
const filled = (text, samples) => text.replace(/\{(\w+)\}/g, (whole, key) => samples[key] ?? whole);

function draw(preview, text, author) {
  preview.querySelector('[data-preview]').replaceChildren(markdownOf(text || ' '));
  preview.querySelector('[data-preview-time]').textContent = now;
  if (!author) return;
  preview.querySelector('[data-preview-author]').textContent = author;
  preview.querySelector('[data-preview-bot]').hidden = author !== 'Kotbo';
}

function dressEditor(editor) {
  const samples = JSON.parse(editor.dataset.samples);
  const steps = JSON.parse(editor.dataset.steps);
  const signature = editor.dataset.signature.trim();
  const { content, name, category, emoji } = editor.elements;
  const count = editor.querySelector('[data-count]');
  const preview = editor.querySelector('.tk-preview');
  const shownSteps = editor.querySelector('[data-steps-shown]');
  const row = {
    emoji: editor.querySelector('[data-row-emoji]'),
    name: editor.querySelector('[data-row-name]'),
    category: editor.querySelector('[data-row-category]'),
  };
  const checked = (step) => editor.querySelector(`[data-step="${step}"]`).checked;

  function update() {
    // Name and text are needed, without counting their spaces.
    for (const field of [name, content]) field.setCustomValidity(field.value.trim() ? '' : editor.dataset.required);
    const length = content.value.length;
    const longest = Number(count.dataset.longest);
    count.textContent = count.dataset.countText.replace('{count}', length.toLocaleString(lang)).replace('{max}', longest.toLocaleString(lang));
    count.classList.toggle('is-over', length > longest);
    const text = filled(content.value, samples);
    draw(preview, signature ? `${text}\n\n${filled(signature, samples)}` : text);
    // The order they really run in: the message, the actions, closing last.
    const done = [steps.message];
    if (checked('retype')) done.push(steps.retype);
    if (checked('adds') || checked('removes')) done.push(steps.roles);
    if (checked('requestSatisfaction')) done.push(steps.survey);
    if (checked('closeTicket')) done.push(steps.close);
    shownSteps.textContent = done.join(' → ');
    const picked = editor.querySelector('[data-emoji-field] [data-shown]');
    row.emoji.replaceChildren(...(emoji.value && picked ? [...picked.cloneNode(true).childNodes] : []));
    row.name.textContent = name.value || row.name.dataset.empty;
    row.category.textContent = category.value ? `· ${category.value}` : '';
  }

  editor.addEventListener('input', update);
  editor.addEventListener('change', update);
  update();
}

function dressSignature(signatureForm) {
  const samples = JSON.parse(signatureForm.dataset.samples);
  const me = signatureForm.dataset.me;
  const preview = signatureForm.querySelector('.tk-preview');
  const { content, sendAsMe } = signatureForm.elements;
  const update = () => {
    const text = content.value.replace('{staff}', `@${me}`).replace('{server}', samples.server);
    draw(preview, text, sendAsMe.checked ? me : 'Kotbo');
  };
  signatureForm.addEventListener('input', update);
  signatureForm.addEventListener('change', update);
  update();
}

function dressArticle(editor) {
  const { title, content } = editor.elements;
  const count = editor.querySelector('[data-count]');
  const preview = editor.querySelector('.tk-preview');
  const usual = title.labels[0].textContent.trim();
  const longest = Number(count.dataset.longest);
  function update() {
    const { length } = content.value;
    const isOver = length > longest;
    title.setCustomValidity(title.value.trim() ? '' : editor.dataset.required);
    if (!content.value.trim()) content.setCustomValidity(editor.dataset.required);
    else content.setCustomValidity(isOver ? content.dataset.tooLong : '');
    count.textContent = count.dataset.countText.replace('{count}', length.toLocaleString(lang)).replace('{max}', longest.toLocaleString(lang));
    count.classList.toggle('is-over', isOver);
    draw(preview, `**${title.value || usual}**\n\n${content.value || ' '}`);
  }
  editor.addEventListener('input', update);
  update();
}

function dress(within) {
  within.querySelectorAll('[data-article-editor]').forEach(dressArticle);
  within.querySelectorAll('[data-macro-editor]').forEach(dressEditor);
  within.querySelectorAll('[data-ticket-signature]').forEach(dressSignature);
}

dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));
