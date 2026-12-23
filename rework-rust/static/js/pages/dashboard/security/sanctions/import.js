// The import of sanctions kept by another bot, as `ImportSanctionsModal.svelte`
// and `importParser.ts`: a JSON, CSV or XLSX file, whose columns are guessed
// from their headings and may be corrected before anything is sent.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const box = document.querySelector('[data-import]');
const labels = JSON.parse(document.getElementById('sc-import-fields')?.textContent ?? '{}');

// ── Reading the file ──
const FIELDS = ['type', 'targetUserId', 'targetTag', 'moderatorUserId', 'moderatorTag', 'reason', 'createdAt', 'durationSeconds'];
const HINTS = {
  type: ['type', 'action', 'sanction', 'sanctiontype', 'punishment', 'casetype', 'punishmenttype'],
  targetUserId: ['userid', 'targetid', 'targetuserid', 'memberid', 'user id', 'discord id', 'discordid', 'target', 'victimid', 'id'],
  targetTag: ['username', 'user', 'tag', 'membertag', 'name', 'targetname', 'usertag', 'victim'],
  moderatorUserId: ['moderatorid', 'modid', 'staffid', 'executorid', 'responsableid'],
  moderatorTag: ['moderator', 'mod', 'staff', 'executor', 'moderatortag', 'responsable', 'issuer', 'author'],
  reason: ['reason', 'motif', 'description', 'raison', 'note'],
  createdAt: ['date', 'createdat', 'timestamp', 'time', 'issuedat', 'created', 'dateadded'],
  durationSeconds: ['duration', 'durationseconds', 'length', 'timeleft', 'temps'],
};
const normalizedHeader = (header) => header.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]/g, '');
function guessedMapping(headers) {
  const mapping = {};
  for (const field of FIELDS) {
    const match = headers.find((header) => HINTS[field].includes(normalizedHeader(header)));
    if (match) mapping[field] = match;
  }
  return mapping;
}

// A cell holding a number is read as one, as SheetJS does; but not a Discord id,
// which a number would round (`importParser.ts` lost its last digits).
const cellValue = (text) => (/^-?\d{1,15}(\.\d+)?$/.test(text.trim()) ? Number(text) : text);

function csvRows(text) {
  const clean = text.replace(/^\uFEFF/, '');
  const firstLine = clean.split(/\r?\n/, 1)[0];
  const separator = [',', ';', '\t'].reduce((best, each) => (firstLine.split(each).length > firstLine.split(best).length ? each : best), ',');
  const lines = [];
  let line = [];
  let field = '';
  let quoted = false;
  for (let i = 0; i < clean.length; i += 1) {
    const char = clean[i];
    if (quoted) {
      if (char === '"' && clean[i + 1] === '"') { field += '"'; i += 1; }
      else if (char === '"') quoted = false;
      else field += char;
    } else if (char === '"') quoted = true;
    else if (char === separator) { line.push(field); field = ''; }
    else if (char === '\n' || char === '\r') {
      if (char === '\r' && clean[i + 1] === '\n') i += 1;
      line.push(field);
      lines.push(line);
      line = [];
      field = '';
    } else field += char;
  }
  if (field || line.length) { line.push(field); lines.push(line); }
  return lines.filter((each) => each.some((cell) => cell !== ''));
}

// An `.xlsx` is a zip: its central directory says where each file lies.
async function zipFiles(buffer) {
  const view = new DataView(buffer);
  let end = buffer.byteLength - 22;
  while (end >= 0 && view.getUint32(end, true) !== 0x06054b50) end -= 1;
  if (end < 0) throw new Error('zip');
  const files = new Map();
  let at = view.getUint32(end + 16, true);
  const decoder = new TextDecoder();
  for (let n = view.getUint16(end + 10, true); n > 0; n -= 1) {
    const method = view.getUint16(at + 10, true);
    const size = view.getUint32(at + 20, true);
    const nameLength = view.getUint16(at + 28, true);
    const skipped = nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
    const local = view.getUint32(at + 42, true);
    const name = decoder.decode(new Uint8Array(buffer, at + 46, nameLength));
    files.set(name, { method, size, local });
    at += 46 + skipped;
  }
  return async (name) => {
    const file = files.get(name);
    if (!file) return null;
    const start = file.local + 30 + view.getUint16(file.local + 26, true) + view.getUint16(file.local + 28, true);
    const bytes = new Uint8Array(buffer, start, file.size);
    if (file.method === 0) return decoder.decode(bytes);
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
    return new Response(stream).text();
  };
}
const xml = (text) => new DOMParser().parseFromString(text, 'application/xml');
const columnOf = (reference) => [...reference.replace(/\d+$/, '')].reduce((sum, letter) => sum * 26 + letter.charCodeAt(0) - 64, 0) - 1;

async function sheetRows(buffer) {
  const read = await zipFiles(buffer);
  const workbook = xml(await read('xl/workbook.xml'));
  const first = workbook.getElementsByTagName('sheet')[0];
  if (!first) return [];
  const link = first.getAttribute('r:id') ?? first.getAttributeNS('http://schemas.openxmlformats.org/officeDocument/2006/relationships', 'id');
  const relations = xml(await read('xl/_rels/workbook.xml.rels'));
  const target = [...relations.getElementsByTagName('Relationship')].find((each) => each.getAttribute('Id') === link)?.getAttribute('Target') ?? 'worksheets/sheet1.xml';
  const path = target.startsWith('/') ? target.slice(1) : `xl/${target}`;
  const shared = await read('xl/sharedStrings.xml');
  const strings = shared ? [...xml(shared).getElementsByTagName('si')].map((each) => [...each.getElementsByTagName('t')].map((part) => part.textContent).join('')) : [];
  const sheet = xml(await read(path));
  return [...sheet.getElementsByTagName('row')].map((row) => {
    const cells = [];
    [...row.getElementsByTagName('c')].forEach((cell, index) => {
      const kind = cell.getAttribute('t');
      const value = cell.getElementsByTagName('v')[0]?.textContent ?? '';
      const column = cell.hasAttribute('r') ? columnOf(cell.getAttribute('r')) : index;
      cells[column] = kind === 's' ? strings[Number(value)] ?? ''
        : kind === 'inlineStr' ? [...cell.getElementsByTagName('t')].map((part) => part.textContent).join('')
          : kind === 'b' ? value === '1'
            : kind === 'str' || kind === 'e' ? value
              : value === '' ? '' : Number(value);
    });
    return Array.from(cells, (cell) => cell ?? '');
  }).filter((cells) => cells.some((cell) => cell !== ''));
}

// As `sheet_to_json(sheet, { defval: '' })`: the first line names the columns.
function objectsOf(lines) {
  const [head = [], ...rest] = lines;
  const headers = head.map(String);
  return { headers, rows: rest.map((cells) => Object.fromEntries(headers.map((header, i) => [header, cells[i] ?? '']))) };
}

async function parsed(file) {
  const name = file.name.toLowerCase();
  if (name.endsWith('.json')) {
    const data = JSON.parse(await file.text());
    const list = Array.isArray(data) ? data : Array.isArray(data?.sanctions) ? data.sanctions : Array.isArray(data?.cases) ? data.cases : [];
    const rows = list.filter((row) => row && typeof row === 'object');
    return { headers: [...new Set(rows.flatMap(Object.keys))], rows };
  }
  if (name.endsWith('.csv')) return objectsOf(csvRows(await file.text()).map((cells) => cells.map(cellValue)));
  return objectsOf(await sheetRows(await file.arrayBuffer()));
}

// ── Making a sanction of a row ──
const TYPES = {
  warn: 'WARN', warning: 'WARN', avertissement: 'WARN', avertir: 'WARN',
  kick: 'KICK', expulsion: 'KICK', expulser: 'KICK',
  mute: 'TIMEOUT', timeout: 'TIMEOUT', tempmute: 'TIMEOUT', temporarymute: 'TIMEOUT',
  tempban: 'TEMP_BAN', temporaryban: 'TEMP_BAN',
  ban: 'BAN', banned: 'BAN', permban: 'BAN', permanentban: 'BAN', bannissement: 'BAN',
  softban: 'SOFTBAN',
};
const typeOf = (raw) => (raw === null || raw === undefined ? null : TYPES[String(raw).toLowerCase().trim().replace(/[\s_-]+/g, '')] ?? null);
const snowflakeOf = (raw) => (raw === null || raw === undefined ? null : String(raw).match(/\d{17,20}/)?.[0] ?? null);
const UNITS = {
  s: 1, sec: 1, secs: 1, second: 1, seconds: 1, seconde: 1, secondes: 1,
  m: 60, min: 60, mins: 60, minute: 60, minutes: 60,
  h: 3600, hr: 3600, hrs: 3600, hour: 3600, hours: 3600, heure: 3600, heures: 3600,
  d: 86400, day: 86400, days: 86400, j: 86400, jour: 86400, jours: 86400,
  w: 604800, week: 604800, weeks: 604800, semaine: 604800, semaines: 604800,
};
function secondsOf(raw) {
  if (raw === null || raw === undefined || raw === '') return null;
  if (typeof raw === 'number') return raw > 0 ? Math.floor(raw) : null;
  const text = String(raw).trim().toLowerCase();
  if (!text || text === '0' || text === 'permanent' || text === 'perm' || text === 'never') return null;
  if (/^\d+$/.test(text)) return parseInt(text, 10);
  let total = 0;
  let matched = false;
  for (const [, value, unit] of text.matchAll(/(\d+(?:\.\d+)?)\s*([a-z]+)/g)) {
    if (!UNITS[unit]) continue;
    total += parseFloat(value) * UNITS[unit];
    matched = true;
  }
  return matched ? Math.round(total) : null;
}
function dateOf(raw) {
  if (raw === null || raw === undefined || raw === '') return null;
  if (typeof raw === 'number') {
    if (raw > 1e12) return new Date(raw).toISOString();
    if (raw > 1e9) return new Date(raw * 1000).toISOString();
    if (raw > 20000 && raw < 80000) return new Date(Date.UTC(1899, 11, 30) + raw * 86400000).toISOString();
    return null;
  }
  const date = new Date(String(raw).trim());
  return Number.isNaN(date.getTime()) ? null : date.toISOString();
}

if (box) {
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
    return valid;
  }

  function drawMapping() {
    part('mapping').replaceChildren(...FIELDS.map((field) => {
      const id = `sc-import-${field}`;
      const label = Object.assign(document.createElement('label'), { className: 'field__label', htmlFor: id, textContent: labels[field] ?? field });
      const select = Object.assign(document.createElement('select'), { className: 'input input--sm', id });
      select.append(new Option(words.none, ''), ...headers.map((header) => new Option(header, header, false, mapping[field] === header)));
      select.addEventListener('change', () => {
        mapping = { ...mapping, [field]: select.value || undefined };
        drawPreview();
      });
      const wrap = Object.assign(document.createElement('div'), { className: 'field' });
      wrap.append(label, select);
      return wrap;
    }));
  }

  function reset() {
    headers = [];
    rows = [];
    mapping = {};
    fileInput.value = '';
    part('source').value = '';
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
      drawMapping();
      drawPreview();
    }
  });

  submit.addEventListener('click', async () => {
    const valid = drawPreview();
    if (!valid.length) return;
    submit.disabled = true;
    submit.textContent = words.importing;
    const source = part('source').value.trim() || undefined;
    try {
      const answer = await send('POST', `${words.api}/sanctions/import`, {
        rows: valid.map(({ errors, ...row }) => ({ ...row, reason: row.reason || words.defaultReason })),
        source,
      });
      notices.success(say(words.summary, { imported: answer?.imported ?? 0, skipped: answer?.skippedDuplicates ?? 0, errors: answer?.errors?.length ?? 0 }));
      location.reload();
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' && reason ? reason : words.failed);
      drawPreview();
    }
  });

  // Closed, the modal forgets the file, as `closeModal`.
  box.closest('dialog')?.addEventListener('close', reset);
}
