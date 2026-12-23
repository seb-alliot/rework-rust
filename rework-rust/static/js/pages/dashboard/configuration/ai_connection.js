// `pages/dashboard/configuration/ai_connection.html`, as `MCPSettings.svelte`:
// the form of a new key and what it shows once made, the direct links, the
// guide of each assistant, and the widget to embed.
import { notices } from 'kotbo/notices';

const page = document.querySelector('[data-connection]');
const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');

/** Writes `value` in a `copy_row`: in its code, and in what its button copies. */
function fillRow(row, value) {
  row.querySelector('.copy-row__value').textContent = value;
  row.querySelector('[data-copies]').dataset.copies = value;
}

async function read(address) {
  const response = await fetch(address, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(String(response.status));
  return response.json();
}

/** A link that opens the server without a key, valid for a while. */
async function directLink(address) {
  const answer = await read(address);
  return answer?.directUrl ? answer : null;
}

// ── Direct links ────────────────────────────────────────────────────────────

for (const part of document.querySelectorAll('[data-direct]')) {
  const button = part.querySelector('[data-generates]');
  const made = part.querySelector('.ai-direct__made');
  button.addEventListener('click', async () => {
    const label = button.textContent;
    button.disabled = true;
    button.textContent = button.dataset.generating;
    try {
      const link = await directLink(part.dataset.direct);
      if (!link) throw new Error('no link');
      fillRow(made.querySelector('.copy-row'), link.directUrl);
      made.querySelector('[data-expiry]').textContent = fill(page.dataset.expires, { date: new Date(link.expiresAt).toLocaleDateString(document.documentElement.lang) });
      made.hidden = false;
      button.hidden = true;
      await navigator.clipboard.writeText(link.directUrl).catch(() => {});
    } catch {
      notices.error(page.dataset.directFailed);
      button.disabled = false;
      button.textContent = label;
    }
  });
}

// ── The widget ──────────────────────────────────────────────────────────────

const widget = document.querySelector('[data-widget]');
if (widget) {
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
}

// ── A new key ───────────────────────────────────────────────────────────────

const form = document.getElementById('ai-new-key');
if (form) {
  const dialog = form.closest('dialog');
  const name = form.elements.name;
  const boxes = [...form.querySelectorAll('[name="permissions"]')];
  const submit = dialog.querySelector('[type="submit"][form="ai-new-key"]');
  const summary = dialog.querySelector('[data-summary]');
  const ticked = () => boxes.filter((box) => box.checked).map((box) => box.value);
  let isMade = false;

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

  form.addEventListener('kotbo:write', ({ detail }) => {
    for (const body of detail.bodies) body.name = String(body.name ?? '').trim();
  });

  // The secret is shown once: the page doesn't reload before it is closed.
  form.addEventListener('kotbo:written', async (event) => {
    const made = event.detail.answer;
    if (!made?.fullKey) return;
    event.preventDefault();
    isMade = true;
    const created = dialog.querySelector('[data-created]');
    fillRow(created.querySelector('[data-created-id] .copy-row'), made.id);
    fillRow(created.querySelector('[data-created-secret] .copy-row'), made.fullKey);
    form.hidden = true;
    created.hidden = false;
    dialog.querySelector('.modal__title').textContent = form.dataset.createdTitle;
    dialog.querySelector('.modal__description')?.remove();
    dialog.classList.replace('modal--lg', 'modal--md');
    dialog.querySelector('[data-form-footer]').hidden = true;
    dialog.querySelector('[data-done]').hidden = false;
    const link = await directLink(`${form.dataset.writes.split(' ')[1]}/${made.id}/direct-url`).catch(() => null);
    if (link) {
      const direct = created.querySelector('[data-created-direct]');
      fillRow(direct.querySelector('.copy-row'), link.directUrl);
      direct.hidden = false;
    }
  });
  dialog.querySelector('[data-done]').addEventListener('click', () => dialog.close());
  dialog.addEventListener('close', () => { if (isMade) location.reload(); });
}

// ── The guide of each assistant ─────────────────────────────────────────────

document.querySelector('#ai-help')?.addEventListener('click', ({ target }) => {
  const picked = target.closest('[data-shows-guide]');
  if (!picked) return;
  const help = picked.closest('.ai-help');
  for (const button of help.querySelectorAll('[data-shows-guide]')) button.setAttribute('aria-pressed', String(button === picked));
  for (const guide of help.querySelectorAll('[data-guide]')) guide.hidden = guide.dataset.guide !== picked.dataset.showsGuide;
});
