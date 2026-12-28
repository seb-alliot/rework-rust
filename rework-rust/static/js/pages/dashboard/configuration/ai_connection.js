// `pages/dashboard/configuration/ai_connection.html`, as `MCPSettings.svelte`:
// the form of a new key, the guide of each assistant, and the widget to embed. A
// direct link is copied as soon as it is made.
import { onPage } from 'kotbo/page';

/** Writes `value` in a `copy_row`: in its code, and in what its button copies. */
function fillRow(row, value) {
  row.querySelector('.copy-row__value').textContent = value;
  row.querySelector('[data-copies]').dataset.copies = value;
}
const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');

// ── The widget ──────────────────────────────────────────────────────────────

onPage('[data-widget]:not(.us-widget)', (widget) => {
  const frame = widget.querySelector('iframe');
  const theme = widget.querySelector('[data-widget-theme]');
  const code = widget.querySelector('.copy-row');
  let type = 'stats';
  const show = () => {
    const address = `${widget.dataset.widget}?type=${type}&theme=${theme.dataset.widgetTheme}`;
    if (frame.getAttribute('src') !== address) frame.src = address;
    theme.textContent = theme.dataset.widgetTheme === 'dark' ? widget.dataset.dark : widget.dataset.light;
    for (const choice of widget.querySelectorAll('[data-widget-type]')) choice.setAttribute('aria-pressed', String(choice.dataset.widgetType === type));
    fillRow(code, `<iframe src="${address}" width="100%" height="210" frameborder="0" loading="lazy" style="border-radius:14px;overflow:hidden;"></iframe>`);
  };
  widget.addEventListener('click', ({ target }) => {
    const choice = target.closest('[data-widget-type]');
    if (choice) type = choice.dataset.widgetType;
    else if (target.closest('[data-widget-theme]')) theme.dataset.widgetTheme = theme.dataset.widgetTheme === 'dark' ? 'light' : 'dark';
    else return;
    show();
  });
  show();
});

// ── How the server talks ────────────────────────────────────────────────────

function countTone() {
  const form = document.querySelector('#ai-tone');
  if (!form) return;
  const { value, maxLength } = form.elements.mcp_tone;
  form.querySelector('[data-tone-length]').textContent = `${value.length} / ${maxLength}`;
}
document.addEventListener('input', ({ target }) => {
  if (target.closest('#ai-tone')) countTone();
});
document.addEventListener('kotbo:added', countTone);
countTone();

// ── A new key ───────────────────────────────────────────────────────────────

/** The form of a new key, in the dialog htmx puts in the page. */
function dress(form) {
  const dialog = form.closest('dialog');
  const name = form.elements.name;
  const boxes = [...form.querySelectorAll('[name="permissions"]')];
  const submit = dialog.querySelector('[type="submit"][form="ai-new-key"]');
  const summary = dialog.querySelector('[data-summary]');
  const ticked = () => boxes.filter((box) => box.checked).map((box) => box.value);

  const show = () => {
    const now = ticked();
    for (const preset of form.querySelectorAll('[data-ticks]')) {
      const wanted = preset.dataset.ticks.split(' ').filter(Boolean);
      preset.setAttribute('aria-pressed', String(wanted.length === now.length && wanted.every((value) => now.includes(value))));
    }
    for (const section of form.querySelectorAll('[data-section]')) {
      const own = [...section.querySelectorAll('[name="permissions"]')];
      const on = own.filter((box) => box.checked).length;
      const count = section.querySelector('[data-counts]');
      count.textContent = fill(count.dataset.counts, { selected: on, total: own.length });
      const toggle = section.querySelector('[data-ticks-section]');
      const isFull = on === own.length;
      toggle.querySelector('span').textContent = isFull ? toggle.dataset.none : toggle.dataset.all;
      toggle.querySelector('use')?.setAttribute('href', toggle.querySelector('use').getAttribute('href').replace(/#.*$/, isFull ? '#square' : '#check-square'));
    }
    const writes = now.filter((value) => value.startsWith('WRITE_')).length;
    summary.textContent = fill(summary.dataset.summary, { read: now.length - writes, write: writes });
    form.querySelector('[data-write-warning]').hidden = writes === 0;
    const isNamed = Boolean(name.value.trim());
    submit.disabled = !isNamed || now.length === 0;
    submit.title = !isNamed ? submit.dataset.needsName : now.length === 0 ? submit.dataset.needsPermission : '';
  };

  form.addEventListener('click', ({ target }) => {
    const preset = target.closest('[data-ticks]');
    const section = target.closest('[data-ticks-section]')?.closest('[data-section]');
    if (preset) {
      const wanted = preset.dataset.ticks.split(' ');
      for (const box of boxes) box.checked = wanted.includes(box.value);
    } else if (section) {
      const own = [...section.querySelectorAll('[name="permissions"]')];
      const isFull = own.every((box) => box.checked);
      for (const box of own) box.checked = !isFull;
    } else return;
    show();
  });
  form.addEventListener('input', show);
  form.addEventListener('change', show);
  show();
}

const formIn = (part) => part.querySelector('#ai-new-key');
if (formIn(document)) dress(formIn(document));
document.addEventListener('kotbo:added', ({ target }) => {
  if (formIn(target)) dress(formIn(target));
  if (target.matches?.('[data-direct-made]')) navigator.clipboard.writeText(target.querySelector('[data-copies]').dataset.copies).catch(() => {});
});

// ── The guide of each assistant ─────────────────────────────────────────────

onPage('#ai-help', (dialog) => dialog.addEventListener('click', ({ target }) => {
  const picked = target.closest('[data-shows-guide]');
  if (!picked) return;
  const help = picked.closest('.ai-help');
  for (const button of help.querySelectorAll('[data-shows-guide]')) button.setAttribute('aria-pressed', String(button === picked));
  for (const guide of help.querySelectorAll('[data-guide]')) guide.hidden = guide.dataset.guide !== picked.dataset.showsGuide;
}));
