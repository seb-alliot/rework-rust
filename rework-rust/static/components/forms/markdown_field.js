// `forms/markdown_field.html`: writes the marks of Discord around what is
// selected, fills the text with a template and shows what it will look like.
// A text already written, in `data-markdown`, is drawn the same way.
import { markdownOf, readMarkdown } from 'kotbo/markdown';
import { confirms } from 'kotbo/notices';
import { onPart } from 'kotbo/page';

const SHORTCUTS = { b: '**', i: '*', u: '__' };

const dressed = new WeakSet();

function dress(field) {
  if (dressed.has(field)) return;
  dressed.add(field);
  const text = field.querySelector('textarea');
  const shown = field.querySelector('[data-shown-markdown]');
  const preview = field.querySelector('[data-previews]');
  const { sample, replaces, replacesAbout, replacesLabel, none } = field.dataset;

  const count = () => { field.querySelector('[data-count]').textContent = text.value.length; };
  const write = (content, from, to) => {
    text.focus();
    text.setRangeText(content, from, to, 'end');
    text.dispatchEvent(new Event('input', { bubbles: true }));
  };

  function surround(before, after = before) {
    const { selectionStart: start, selectionEnd: end } = text;
    const words = text.value.slice(start, end) || sample;
    write(before + words + after, start, end);
    text.setSelectionRange(start + before.length, start + before.length + words.length);
  }

  /** Puts `mark` before the line, or takes it away. */
  function startLine(mark) {
    const { selectionStart: start, selectionEnd: end } = text;
    const line = text.value.lastIndexOf('\n', start - 1) + 1;
    const has = text.value.startsWith(mark, line);
    write(has ? '' : mark, line, has ? line + mark.length : line);
    const by = has ? -mark.length : mark.length;
    text.setSelectionRange(Math.max(line, start + by), Math.max(line, end + by));
  }

  function show(isShown) {
    preview.setAttribute('aria-pressed', String(isShown));
    text.hidden = isShown;
    shown.hidden = !isShown;
    if (isShown) shown.replaceChildren(text.value.trim() ? markdownOf(text.value) : none);
  }

  function mark(kind) {
    if (kind === 'block') surround('```\n', '\n```');
    else if (kind === 'line') write('\n---\n', text.selectionStart, text.selectionEnd);
    else surround(kind);
  }

  field.addEventListener('click', async ({ target }) => {
    const button = target.closest('button');
    if (!button) return;
    const { mark: kind, start, template } = button.dataset;
    if (button === preview) return show(shown.hidden);
    if (kind || start || template) show(false);
    if (kind) mark(kind);
    else if (start) startLine(start);
    else if (template && (!text.value.trim() || await confirms({ title: replaces, description: replacesAbout, confirmLabel: replacesLabel, tone: 'warning' }))) write(template.replaceAll('\\n', '\n'), 0, text.value.length);
  });
  text.addEventListener('keydown', (event) => {
    const kind = (event.ctrlKey || event.metaKey) && SHORTCUTS[event.key.toLowerCase()];
    if (!kind) return;
    event.preventDefault();
    surround(kind);
  });
  text.addEventListener('input', count);
  count();
}

onPart('[data-markdown-field]', dress);
onPart('[data-markdown]', (element) => {
  if (dressed.has(element)) return;
  dressed.add(element);
  readMarkdown(element);
});
