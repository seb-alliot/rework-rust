// `/admin/content` (`pages/administration/banned_words.html`): a word is saved
// a moment after its last change, and a list pasted or read in a file is shown
// before it is sent.
import { onPage } from 'kotbo/page';

const PAUSE = 650;
const LONGEST = 100;
const OFF = /^(false|0|off|no|non)$/i;
const pauses = new WeakMap();

document.addEventListener('input', ({ target }) => {
  const line = target.closest('[data-saves-itself]');
  if (!line) return;
  clearTimeout(pauses.get(line));
  pauses.set(line, setTimeout(() => { if (line.isConnected) line.requestSubmit(); }, PAUSE));
});
// What is removed must not be saved again.
document.addEventListener('kotbo:write', ({ target }) => clearTimeout(pauses.get(target.closest('[data-saves-itself]'))), { capture: true });

function rowsOfJson(read) {
  const rows = Array.isArray(read) ? read : Array.isArray(read.words) ? read.words : [];
  return rows.filter((row) => row && ['string', 'object'].includes(typeof row))
    .map((row) => (typeof row === 'string' ? { word: row } : { word: String(row.word ?? ''), category: row.category, enabled: row.enabled !== false }));
}

function rowsOfLines(text) {
  return text.split(/\r?\n/)
    .map((line) => line.replace(/^\uFEFF/, '').split(/[;,\t]/).map((part) => part.trim()).filter(Boolean))
    .filter((parts) => parts.length && !(/^word$/i.test(parts[0]) && parts.length > 1))
    .map(([word, category, enabled]) => ({ word, category, enabled: !enabled || !OFF.test(enabled) }));
}

function rowsIn(text) {
  try {
    const read = JSON.parse(text);
    if (read) return rowsOfJson(read);
  } catch {
    // Not JSON: a word a line.
  }
  return rowsOfLines(text);
}

onPage('#word-import', (form) => {
  const written = form.querySelector('textarea');
  const picker = form.querySelector('[type="file"]');
  const reset = form.querySelector('[data-resets]');
  const loaded = form.querySelector('[data-loaded]');
  const nothing = form.querySelector('[data-nothing]');
  const preview = form.querySelector('[data-preview]');
  const drafts = preview.querySelector('[data-drafts]');
  const title = preview.querySelector('[data-said]');
  const model = preview.querySelector('template');

  function draw(isAsked) {
    const count = drafts.children.length;
    title.textContent = title.dataset.said.replace('{n}', count);
    preview.hidden = !count;
    nothing.hidden = !isAsked || count > 0;
    reset.hidden = !written.value && !count;
  }

  function analyse() {
    const rows = rowsIn(written.value.trim()).map((row) => ({ ...row, word: row.word.trim().toLowerCase().slice(0, LONGEST) })).filter(({ word }) => word);
    drafts.replaceChildren(...rows.map(({ word, category, enabled = true }) => {
      const line = model.content.firstElementChild.cloneNode(true);
      const [field, categories, isOn] = line.querySelectorAll('input, select');
      field.value = word;
      if ([...categories.options].some(({ value }) => value === category)) categories.value = category;
      isOn.checked = enabled;
      return line;
    }));
    draw(true);
  }

  function forget() {
    written.value = '';
    loaded.textContent = '';
    drafts.replaceChildren();
    draw(false);
  }

  form.querySelector('[data-analyses]').addEventListener('click', analyse);
  reset.addEventListener('click', forget);
  form.addEventListener('kotbo:written', forget);
  written.addEventListener('input', () => { reset.hidden = !written.value && !drafts.children.length; });
  drafts.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-drops]')) return;
    target.closest('fieldset').remove();
    draw(true);
  });
  picker.addEventListener('change', async () => {
    const [file] = picker.files;
    if (!file) return;
    written.value = await file.text();
    loaded.textContent = loaded.dataset.loaded.replace('{name}', file.name);
    picker.value = '';
    analyse();
  });
});
