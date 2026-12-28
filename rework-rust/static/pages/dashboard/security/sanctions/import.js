// The import of sanctions kept by another bot, as `ImportSanctionsModal.svelte`
// and `importParser.ts`: a JSON, CSV or XLSX file, whose columns are guessed
// from their headings and may be corrected before anything is sent. The form then
// sends the rows as JSON, through htmx.
import { onPart } from 'kotbo/page';
import { guessedMapping } from './import/columns.js';
import { parsed } from './import/file_reading.js';
import { dateOf, secondsOf, snowflakeOf, typeOf } from './import/row_values.js';

function run(box) {
  const words = box.dataset;
  const say = (text, values) => Object.entries(values).reduce((all, [name, value]) => all.replaceAll(`{${name}}`, value), text);
  const PREVIEW = 20;
  const part = (name) => box.querySelector(`[data-import-${name}]`);
  const fileInput = part('file');
  const submit = part('submit');
  let headers = [];
  let rows = [];
  let mapping = {};

  function normalized(row) {
    const get = (field) => (mapping[field] ? row[mapping[field]] : undefined);
    const text = (field) => {
      const raw = get(field);
      return raw ? String(raw).trim() : null;
    };
    const errors = [];
    const type = typeOf(get('type'));
    if (!type) errors.push(words.badType);
    const targetUserId = snowflakeOf(get('targetUserId'));
    if (!targetUserId) errors.push(words.badTarget);
    const createdAt = dateOf(get('createdAt'));
    if (!createdAt) errors.push(words.badDate);
    return {
      type, targetUserId, targetTag: text('targetTag'), moderatorUserId: snowflakeOf(get('moderatorUserId')), moderatorTag: text('moderatorTag'),
      reason: text('reason') ?? '', createdAt, durationSeconds: secondsOf(get('durationSeconds')), errors,
    };
  }

  const cell = (text, className) => Object.assign(document.createElement('td'), { textContent: text, className: className ?? '' });
  function drawPreview() {
    const all = rows.map(normalized);
    const valid = all.filter((row) => !row.errors.length);
    const invalid = all.filter((row) => row.errors.length);
    part('counts').textContent = say(words.previewHint, { valid: valid.length, invalid: invalid.length });
    part('nothing').hidden = valid.length > 0;
    part('preview-wrap').hidden = valid.length === 0;
    part('rows').replaceChildren(...valid.slice(0, PREVIEW).map((row) => {
      const line = document.createElement('tr');
      line.append(cell(row.type, 'sc-strong'), cell(row.targetTag || row.targetUserId), cell(row.moderatorTag || row.moderatorUserId || '-'),
        cell(row.reason || '-', 'sc-ellipsis'), cell(new Date(row.createdAt).toLocaleString(document.documentElement.lang)), cell(row.durationSeconds ? `${row.durationSeconds}s` : '-'));
      return line;
    }));
    const more = part('more');
    more.hidden = valid.length <= PREVIEW;
    more.textContent = say(words.more, { count: valid.length - PREVIEW });
    part('errors').hidden = invalid.length === 0;
    part('error-count').textContent = invalid.length;
    part('error-list').replaceChildren(...invalid.slice(0, PREVIEW).map((row) => Object.assign(document.createElement('li'), { textContent: row.errors.join(' ') })));
    submit.textContent = say(words.submit, { count: valid.length });
    submit.disabled = valid.length === 0;
    part('sent').value = JSON.stringify(valid.map(({ errors, ...row }) => ({ ...row, reason: row.reason || words.defaultReason })));
  }

  const selects = [...box.querySelectorAll('select[data-import-field]')];
  function fillMapping() {
    for (const select of selects) {
      const chosen = mapping[select.dataset.importField];
      select.replaceChildren(new Option(words.none, ''), ...headers.map((header) => new Option(header, header, false, header === chosen)));
    }
  }
  part('mapping').addEventListener('change', ({ target }) => {
    mapping = { ...mapping, [target.dataset.importField]: target.value || undefined };
    drawPreview();
  });

  function reset() {
    headers = [];
    rows = [];
    mapping = {};
    fileInput.value = '';
    part('source').value = '';
    part('sent').value = '';
    submit.disabled = true;
    part('error').hidden = true;
    part('mapped').hidden = true;
    part('name').textContent = part('name').dataset.hint ??= part('name').textContent;
  }

  part('pick').addEventListener('click', () => fileInput.click());
  fileInput.addEventListener('change', async () => {
    const file = fileInput.files?.[0];
    if (!file) return;
    const error = part('error');
    error.hidden = true;
    part('name').dataset.hint ??= part('name').textContent;
    part('name').textContent = file.name;
    try {
      ({ headers, rows } = await parsed(file));
      mapping = guessedMapping(headers);
    } catch (reason) {
      headers = [];
      rows = [];
      error.textContent = say(words.parseError, { error: reason instanceof Error ? reason.message : String(reason) });
      error.hidden = false;
    }
    part('mapped').hidden = headers.length === 0;
    if (headers.length) {
      fillMapping();
      drawPreview();
    }
  });

  box.addEventListener('htmx:beforeRequest', () => {
    submit.disabled = true;
    submit.textContent = words.importing;
  });
  box.addEventListener('htmx:afterRequest', ({ detail }) => {
    if (!detail.successful) drawPreview();
  });

  // Closed, the modal forgets the file, as `closeModal`.
  box.closest('dialog')?.addEventListener('close', reset);
}

onPart('[data-import]:has([data-import-sent])', run);
