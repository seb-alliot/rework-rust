// The rows of a JSON, CSV or XLSX file, by the headings of its columns.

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

export async function parsed(file) {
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
