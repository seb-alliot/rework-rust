// What the sanctions page does in the browser, whatever its tab: the export of
// the list, the rows picked for a grouped action, the filters of a column, the
// switch shared with the appeals, the approval of a permission.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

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
const bar = document.querySelector('[data-bulk-bar]');
if (bar) {
  const boxes = () => [...document.querySelectorAll('input[data-selects]')];
  const all = document.querySelector('[data-selects-all]');
  const picked = () => boxes().filter((box) => box.checked).map((box) => box.value);
  const follow = () => {
    const ids = picked();
    bar.hidden = ids.length === 0;
    bar.querySelector('[data-bulk-count]').textContent = bar.dataset.selected.replace('{count}', ids.length);
    all.checked = ids.length > 0 && ids.length === boxes().length;
    all.indeterminate = ids.length > 0 && !all.checked;
  };
  all.addEventListener('change', () => {
    for (const box of boxes()) box.checked = all.checked;
    follow();
  });
  for (const box of boxes()) box.addEventListener('change', follow);
  bar.querySelector('[data-bulk-clear]').addEventListener('click', () => {
    for (const box of boxes()) box.checked = false;
    follow();
  });
  const { api } = bar.dataset;
  for (const button of bar.querySelectorAll('[data-bulk]')) {
    button.addEventListener('click', async () => {
      const ids = picked();
      if (!ids.length) return;
      const question = `${button.dataset.confirm} (${bar.dataset.selected.replace('{count}', ids.length)})`;
      const tone = button.dataset.bulk === 'delete' ? 'danger' : 'warning';
      if (!await asks(question, { confirmLabel: button.textContent.trim(), tone })) return;
      for (const each of bar.querySelectorAll('button')) each.disabled = true;
      try {
        const answer = await send('POST', `${api}/sanctions/bulk`, { action: button.dataset.bulk, sanctionIds: ids });
        notices.success(bar.dataset.done.replace('{count}', answer?.count ?? ids.length));
        location.reload();
      } catch ({ reason }) {
        notices.error(typeof reason === 'string' && reason ? reason : bar.dataset.failed);
        for (const each of bar.querySelectorAll('button')) each.disabled = false;
      }
    });
  }
}

// ── The filters of a column: one panel open at once, its values searched ──
const panels = [...document.querySelectorAll('[data-column-filter]')];
for (const panel of panels) {
  panel.addEventListener('toggle', () => {
    if (panel.open) for (const other of panels) if (other !== panel) other.open = false;
  });
  panel.querySelector('[data-filters-options]')?.addEventListener('input', ({ target }) => {
    const wanted = target.value.trim().toLowerCase();
    let shown = 0;
    for (const label of panel.querySelectorAll('[data-option-label]')) {
      label.hidden = Boolean(wanted) && !label.dataset.optionLabel.includes(wanted);
      shown += label.hidden ? 0 : 1;
    }
    panel.querySelector('[data-no-option]').hidden = shown > 0;
  });
}
document.addEventListener('pointerdown', ({ target }) => {
  for (const panel of panels) if (panel.open && !panel.contains(target)) panel.open = false;
});

// ── Whether a ban sends the way to contest it: written at once ──
for (const toggle of document.querySelectorAll('[data-dm-on-ban]')) {
  toggle.addEventListener('change', async () => {
    toggle.disabled = true;
    try {
      await send(...toggle.dataset.dmOnBan.split(' ', 2), { notifyOnBanDM: toggle.checked });
    } catch {
      toggle.checked = !toggle.checked;
      notices.error(toggle.dataset.failed);
    } finally {
      toggle.disabled = false;
    }
  });
}

// ── A permission approved or refused: a refusal without a reason asks first ──
for (const form of document.querySelectorAll('form[data-reject-confirm]')) {
  let isSure = false;
  form.addEventListener('submit', async (event) => {
    const { submitter } = event;
    const decision = submitter?.dataset.decision ?? 'APPROVED';
    form.elements.decision.value = decision;
    if (isSure || decision !== 'REJECTED' || form.elements.reason.value.trim()) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    isSure = await asks(form.dataset.rejectConfirm, { confirmLabel: form.dataset.rejectLabel, tone: 'warning' });
    if (isSure) form.requestSubmit(submitter);
    isSure = false;
  });
}
