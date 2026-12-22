// A spreadsheet, written in the browser: an `.xlsx` is a zip of a
// few XML files, kept here uncompressed. `rows`: objects whose keys are the
// columns, in the order of the first one.

const encoder = new TextEncoder();
const TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
const crc32 = (bytes) => {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
};

// A control character from Discord would make the sheet unreadable.
// eslint-disable-next-line no-control-regex
const escaped = (text) => String(text).replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
// Excel refuses longer names for a sheet, and some characters.
const sheetName = (name) => name.replace(/[\\/*?:[\]]/g, '_').slice(0, 28) || 'sheet';
const column = (index) => {
  let name = '';
  for (let n = index + 1; n > 0; n = Math.floor((n - 1) / 26)) name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
  return name;
};

function sheet(rows) {
  const titles = Object.keys(rows[0] ?? {});
  // A number stays a number and a boolean a boolean, to be summed and sorted;
  // anything else is a text.
  const written = (cell, place) => (typeof cell === 'number' && Number.isFinite(cell) ? `<c r="${place}"><v>${cell}</v></c>`
    : typeof cell === 'boolean' ? `<c r="${place}" t="b"><v>${cell ? 1 : 0}</v></c>`
    : `<c r="${place}" t="inlineStr"><is><t xml:space="preserve">${escaped(cell ?? '')}</t></is></c>`);
  const line = (cells, at) => `<row r="${at}">${cells.map((cell, index) => written(cell, `${column(index)}${at}`)).join('')}</row>`;
  const lines = [line(titles, 1), ...rows.map((row, index) => line(titles.map((title) => row[title]), index + 2))];
  return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>${lines.join('')}</sheetData></worksheet>`;
}

/** A zip whose files are stored as they are. */
function zip(files) {
  const parts = [];
  const directory = [];
  let offset = 0;
  for (const [name, text] of files) {
    const path = encoder.encode(name);
    const data = encoder.encode(text);
    const crc = crc32(data);
    const local = new DataView(new ArrayBuffer(30));
    local.setUint32(0, 0x04034b50, true);
    local.setUint16(4, 20, true);
    local.setUint16(6, 0x0800, true);
    local.setUint32(14, crc, true);
    local.setUint32(18, data.length, true);
    local.setUint32(22, data.length, true);
    local.setUint16(26, path.length, true);
    const central = new DataView(new ArrayBuffer(46));
    central.setUint32(0, 0x02014b50, true);
    central.setUint16(4, 20, true);
    central.setUint16(6, 20, true);
    central.setUint16(8, 0x0800, true);
    central.setUint32(16, crc, true);
    central.setUint32(20, data.length, true);
    central.setUint32(24, data.length, true);
    central.setUint16(28, path.length, true);
    central.setUint32(42, offset, true);
    parts.push(local, path, data);
    directory.push(central, path);
    offset += 30 + path.length + data.length;
  }
  const size = directory.reduce((sum, part) => sum + part.byteLength, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, size, true);
  end.setUint32(16, offset, true);
  return new Blob([...parts, ...directory, end], { type: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' });
}

/** Downloads `sheets`, each `{ name, rows }`, as `<file>.xlsx`. */
export function downloadSheets(file, sheets) {
  const main = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
  const types = 'application/vnd.openxmlformats-officedocument.spreadsheetml';
  // Two names alike once cut are numbered: Excel refuses twins.
  const names = [];
  for (const { name } of sheets) {
    let own = sheetName(name);
    for (let n = 2; names.includes(own); n += 1) own = `${sheetName(name).slice(0, 25)}_${n}`;
    names.push(own);
  }
  const each = (write) => sheets.map((_, index) => write(index + 1)).join('');
  const blob = zip([
    ['[Content_Types].xml', `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="${types}.sheet.main+xml"/>${each((n) => `<Override PartName="/xl/worksheets/sheet${n}.xml" ContentType="${types}.worksheet+xml"/>`)}</Types>`],
    ['_rels/.rels', `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="${main}/officeDocument" Target="xl/workbook.xml"/></Relationships>`],
    ['xl/workbook.xml', `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="${main}"><sheets>${each((n) => `<sheet name="${escaped(names[n - 1])}" sheetId="${n}" r:id="rId${n}"/>`)}</sheets></workbook>`],
    ['xl/_rels/workbook.xml.rels', `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${each((n) => `<Relationship Id="rId${n}" Type="${main}/worksheet" Target="worksheets/sheet${n}.xml"/>`)}</Relationships>`],
    ...sheets.map(({ rows }, index) => [`xl/worksheets/sheet${index + 1}.xml`, sheet(rows)]),
  ]);
  const link = Object.assign(document.createElement('a'), {
    href: URL.createObjectURL(blob),
    download: `${file.replace(/[^\p{L}\p{N} _-]+/gu, '').trim() || 'export'}.xlsx`,
  });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

/** Downloads `rows` as `<file>.xlsx`, in a sheet named `name`. */
export function downloadSheet(file, name, rows) {
  downloadSheets(file, [{ name, rows }]);
}
