// What the sanctions page does in the browser, whatever its tab: the export of
// the list, the rows picked for a grouped action, the filters of a column, the
// switch shared with the appeals, the approval of a permission. htmx draws the tab
// again: nothing is kept of what it held.

const json = (id) => JSON.parse(document.getElementById(id)?.textContent ?? 'null');

// ── Export, as `exportRows` of the Svelte dashboard ──
const isFormula = (text) => /^[=+\-@]/.test(text) && Number.isNaN(Number(text));
function cell(value) {
  const raw = value === null || value === undefined ? '' : typeof value === 'object' ? JSON.stringify(value) : String(value);
  return `"${(isFormula(raw) ? `'${raw}` : raw).replace(/"/g, '""')}"`;
}
function download(blob, name) {
  const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(blob), download: name });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
const FIELDS = ['id', 'date', 'kind', 'status', 'target', 'target_id', 'moderator', 'reason', 'duration'];
document.addEventListener('click', ({ target }) => {
  const step = target.closest('[data-does^="export-"]')?.dataset.does;
  if (!step) return;
  const name = `kotbo_sanctions_${new Date().toISOString().slice(0, 10)}`;
  if (step === 'export-json') {
    download(new Blob([JSON.stringify(json('sc-export-raw') ?? [], null, 2)], { type: 'application/json;charset=utf-8' }), `${name}.json`);
    return;
  }
  const lines = [json('sc-export-columns').map(cell).join(','), ...(json('sc-export-rows') ?? []).map((row) => FIELDS.map((field) => cell(row[field])).join(','))];
  download(new Blob([`\uFEFF${lines.join('\n')}`], { type: 'text/csv;charset=utf-8;' }), `${name}.csv`);
});

// ── Rows picked, and what is done to them together ──
const boxes = () => [...document.querySelectorAll('input[data-selects]')];
function followPicked() {
  const bar = document.querySelector('[data-bulk-bar]');
  const ids = boxes().filter((box) => box.checked).map((box) => box.value);
  const count = bar.dataset.selected.replace('{count}', ids.length);
  bar.hidden = ids.length === 0;
  bar.querySelector('[data-bulk-count]').textContent = count;
  for (const button of bar.querySelectorAll('[data-question]')) button.dataset.confirms = `${button.dataset.question} (${count})`;
  document.querySelector('[data-picked-ids]').value = ids.join(',');
  const all = document.querySelector('[data-selects-all]');
  all.checked = ids.length > 0 && ids.length === boxes().length;
  all.indeterminate = ids.length > 0 && !all.checked;
}
function pickAll(isPicked) {
  for (const box of boxes()) box.checked = isPicked;
  followPicked();
}
document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-selects-all]')) pickAll(target.checked);
  else if (target.matches('input[data-selects]')) followPicked();
});
document.addEventListener('click', ({ target }) => target.closest('[data-bulk-clear]') && pickAll(false));

// ── The filters of a column: one panel open at once, its values searched ──
const openPanels = () => document.querySelectorAll('[data-column-filter][open]');
// `toggle` doesn't bubble.
document.addEventListener('toggle', ({ target }) => {
  if (!target.matches('[data-column-filter][open]')) return;
  for (const other of openPanels()) if (other !== target) other.open = false;
}, { capture: true });
document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-filters-options]')) return;
  const panel = target.closest('[data-column-filter]');
  const wanted = target.value.trim().toLowerCase();
  let shown = 0;
  for (const label of panel.querySelectorAll('[data-option-label]')) {
    label.hidden = Boolean(wanted) && !label.dataset.optionLabel.includes(wanted);
    shown += label.hidden ? 0 : 1;
  }
  panel.querySelector('[data-no-option]').hidden = shown > 0;
});
document.addEventListener('pointerdown', ({ target }) => {
  for (const panel of openPanels()) if (!panel.contains(target)) panel.open = false;
});

// ── Whether a ban sends the way to contest it: written at once ──
const noticeSwitch = () => document.querySelector('[data-ban-notice]');
document.addEventListener('change', ({ target }) => target.matches('[data-ban-notice]') && target.form.requestSubmit());
document.addEventListener('htmx:beforeRequest', ({ target }) => {
  if (target.id === 'sc-ban-notice') noticeSwitch().disabled = true;
});
document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
  if (target.id !== 'sc-ban-notice') return;
  const toggle = noticeSwitch();
  toggle.disabled = false;
  if (detail.successful) toggle.defaultChecked = toggle.checked;
  else toggle.checked = !toggle.checked;
});

// ── A permission refused without a reason asks first ──
// On the window: before `swapped_forms.js` reads the question.
window.addEventListener('click', ({ target }) => {
  const button = target.closest?.('button[data-confirms-unless-reason]');
  if (!button) return;
  if (button.form.elements.reason.value.trim()) delete button.dataset.confirms;
  else button.dataset.confirms = button.dataset.confirmsUnlessReason;
}, { capture: true });
