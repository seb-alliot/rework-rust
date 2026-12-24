// The export of Analytics (`data-export`): reads the data of the picked
// categories at the addresses the page gives, lays each answer out in sheets,
// and writes the file in the browser: Excel, CSV, a document to print as PDF,
// or one image by chart shown.
//   data-sources='{"activity": [["activite", "/api/…"]]}'
//   data-print-styles="/static/…"              the stylesheet of the printed document
//   data-shown='[["engagement", "/api/…"]]'    what the open view was drawn
//                                              from, kept for the visit
import { downloadSheets } from 'kotbo/xlsx';

let form = null;
const SHOWN_KEY = 'kotbo:analytics-shown';

const cell = (value) => (value === null || value === undefined ? null : ['string', 'number', 'boolean'].includes(typeof value) ? value : JSON.stringify(value));

/** A list becomes a sheet; an object, a sheet by list and one for its lone values. */
function appendSheets(sheets, name, value) {
  if (value === null || value === undefined) return;
  if (Array.isArray(value)) {
    if (!value.length) return;
    sheets.push({
      name,
      rows: value.map((entry, index) => (typeof entry === 'object' && entry !== null
        ? Object.fromEntries(Object.entries(entry).map(([key, held]) => [key, cell(held)]))
        : { index: index + 1, value: cell(entry) })),
    });
    return;
  }
  if (typeof value !== 'object') return;
  const entries = Object.entries(value);
  for (const [key, nested] of entries) if (Array.isArray(nested)) appendSheets(sheets, `${name}_${key}`, nested);
  const alone = entries.filter(([, held]) => !Array.isArray(held));
  if (alone.length) sheets.push({ name: `${name}_resume`, rows: alone.map(([key, held]) => ({ key, value: cell(held) })) });
}

// The keys that name someone, whatever the answer.
const IDENTITY = /^(userId|memberId|name|username|displayName|userName|userTag|inviterTag|inviterId|moderatorId|moderatorName|avatarUrl|avatar)$/;
// A row is about someone when it has one of these; a channel has a `name` too.
const PERSON = /^(userId|memberId|username|displayName|userName|userTag|inviterId|inviterTag|moderatorId|avatarUrl)$/;

/** Each person replaced by « Member n », the same number everywhere, their ids taken out. */
function anonymize(value, label, seen) {
  if (Array.isArray(value)) return value.map((each) => anonymize(each, label, seen));
  if (typeof value !== 'object' || value === null) return value;
  const entries = Object.entries(value);
  const isPerson = entries.some(([key, held]) => PERSON.test(key) && held);
  // The rankings name the member by `id`.
  const key = String(value.userId ?? value.memberId ?? value.inviterId ?? value.moderatorId ?? value.id ?? value.username ?? value.name ?? '');
  if (isPerson && !seen.has(key)) seen.set(key, `${label} ${seen.size + 1}`);
  return Object.fromEntries(entries.map(([name, held]) => (isPerson && (IDENTITY.test(name) || name === 'id')
    ? [name, /name|tag/i.test(name) ? seen.get(key) : null]
    : [name, anonymize(held, label, seen)])));
}

const titlesOf = (sheet) => [...new Set(sheet.rows.flatMap((row) => Object.keys(row)))];

/** Excel refuses a cell over 32,767 characters: the rest goes in columns « key (2) », « key (3) ». */
const splitLongCells = (row) => Object.fromEntries(Object.entries(row).flatMap(([key, value]) => (typeof value === 'string' && value.length > 32767
  ? value.match(/.{1,16383}/gsu).map((part, index) => [index ? `${key} (${index + 1})` : key, part])
  : [[key, value]])));

function csvCell(value) {
  if (value === null) return '';
  // A text that starts like a formula must run nothing in a spreadsheet.
  const text = typeof value === 'string' && /^[=+\-@]/.test(value) ? `'${value}` : String(value);
  return /[",\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
}

function toCsv(sheets) {
  const lines = [];
  for (const sheet of sheets) {
    const titles = titlesOf(sheet);
    lines.push(`# ${sheet.name}`, titles.map(csvCell).join(','), ...sheet.rows.map((row) => titles.map((title) => csvCell(row[title] ?? null)).join(',')), '');
  }
  return lines.join('\n');
}

const escaped = (value) => String(value ?? '').replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`);

/** The document to print: a table by sheet, laid out by the stylesheet at `styles`. */
function toPrintHtml(sheets, title, styles) {
  const cells = (tag, values) => `<tr>${values.map((value) => `<${tag}>${escaped(value)}</${tag}>`).join('')}</tr>`;
  const tables = sheets.map((sheet) => {
    const titles = titlesOf(sheet);
    return `<h2>${escaped(sheet.name)}</h2><table><thead>${cells('th', titles)}</thead><tbody>${sheet.rows.map((row) => cells('td', titles.map((each) => row[each] ?? null))).join('')}</tbody></table>`;
  });
  return `<!doctype html><meta charset="utf-8"><title>${escaped(title)}</title><link rel="stylesheet" href="${escaped(new URL(styles, location.href).href)}"><h1>${escaped(title)}</h1>${tables.join('')}`;
}

function download(content, name, type) {
  const link = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([content], { type })), download: name });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}

/** Opens the browser's printing on a document of its own, which offers « Save as PDF ». */
function print(html) {
  const frame = document.createElement('iframe');
  frame.setAttribute('aria-hidden', 'true');
  // Same origin to be printed, no script: the document only holds tables.
  frame.setAttribute('sandbox', 'allow-same-origin allow-modals');
  frame.className = 'sr-only';
  frame.addEventListener('load', () => {
    frame.contentWindow?.focus();
    frame.contentWindow?.print();
    setTimeout(() => frame.remove(), 60_000);
  });
  frame.srcdoc = html;
  document.body.append(frame);
}

// What a drawing takes from the page's styles, written on each of its parts:
// alone in an image, it no longer has them.
const DRAWN = ['fill', 'fill-opacity', 'stroke', 'stroke-width', 'stroke-opacity', 'stroke-dasharray', 'stroke-linecap', 'stroke-linejoin', 'opacity', 'font-family', 'font-size', 'font-weight', 'text-anchor', 'vector-effect', 'display', 'visibility'];

/** The chart `svg` as a PNG, as large as it is shown. */
async function imageOf(svg) {
  const { width, height } = svg.getBoundingClientRect();
  const copy = svg.cloneNode(true);
  const parts = [svg, ...svg.querySelectorAll('*')];
  [copy, ...copy.querySelectorAll('*')].forEach((part, index) => {
    const style = getComputedStyle(parts[index]);
    // As attributes: an image may not be allowed styles written in it.
    part.removeAttribute('style');
    part.removeAttribute('class');
    for (const name of DRAWN) part.setAttribute(name, style.getPropertyValue(name));
  });
  copy.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
  copy.setAttribute('width', width);
  copy.setAttribute('height', height);
  const image = new Image();
  const address = URL.createObjectURL(new Blob([new XMLSerializer().serializeToString(copy)], { type: 'image/svg+xml' }));
  try {
    await new Promise((resolve, reject) => {
      image.addEventListener('load', resolve);
      image.addEventListener('error', reject);
      image.src = address;
    });
    const scale = 2;
    const canvas = Object.assign(document.createElement('canvas'), { width: width * scale, height: height * scale });
    const context = canvas.getContext('2d');
    context.fillStyle = getComputedStyle(document.body).backgroundColor;
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    return await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(address);
  }
}

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

function say(text, hasFailed = false) {
  const said = form.querySelector('[data-export-said]');
  said.textContent = text;
  said.hidden = !text;
  said.classList.toggle('export__said--failed', hasFailed);
}

async function exportImages() {
  const charts = [...document.querySelectorAll('.anx-page svg')].filter((svg) => {
    const { width, height } = svg.getBoundingClientRect();
    return width >= 280 && height >= 160;
  });
  let count = 0;
  for (const [index, chart] of charts.entries()) {
    const blob = await imageOf(chart);
    if (!blob) continue;
    download(blob, `analytics_${form.dataset.category}_${String(index + 1).padStart(2, '0')}.png`, 'image/png');
    count += 1;
  }
  if (!charts.length) say(form.dataset.noChart, true);
  else if (!count) say(form.dataset.imagesFailed, true);
  else say(filled(form.dataset.imagesDone, { count }));
}

const lot = () => form.querySelector('[name="lot"]:checked');
const format = () => form.elements.format.value;
const pickedCategories = () => (lot().value === 'custom' ? [...form.querySelectorAll('[name="category"]:checked')].map((box) => box.value) : JSON.parse(lot().dataset.takes));
const fileName = () => `analytics_kotbo_${lot().value}_${new Date().toISOString().slice(0, 10)}`;

function shownDuringVisit() {
  try {
    return Object.entries(JSON.parse(sessionStorage.getItem(SHOWN_KEY) ?? '{}')[location.pathname.split('/analytics')[0]] ?? {});
  } catch {
    return [];
  }
}

async function read(address) {
  const response = await fetch(address, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(`GET ${address}: ${response.status}`);
  return response.json();
}

async function collect() {
  const all = JSON.parse(form.dataset.sources);
  const sources = lot().value === 'screen' ? shownDuringVisit() : pickedCategories().flatMap((id) => all[id] ?? []);
  const results = await Promise.allSettled(sources.map(([, address]) => read(address)));
  const sheets = [];
  const people = new Map();
  results.forEach((result, index) => {
    if (result.status !== 'fulfilled') return;
    appendSheets(sheets, sources[index][0], form.elements.masked.checked ? anonymize(result.value, form.dataset.member, people) : result.value);
  });
  return { sheets, failed: results.filter((result) => result.status === 'rejected').length };
}

async function run() {
  if (format() === 'png') return exportImages();
  const { sheets, failed } = await collect();
  if (!sheets.length) return say(form.dataset.noData, true);
  const name = fileName();
  let done = '';
  if (format() === 'pdf') print(toPrintHtml(sheets, name, form.dataset.printStyles));
  else if (format() === 'xlsx') {
    // Every row of a sheet has every column, in the same order.
    downloadSheets(name, sheets.map((sheet) => {
      const rows = sheet.rows.map(splitLongCells);
      const titles = titlesOf({ rows });
      return { name: sheet.name, rows: rows.map((row) => Object.fromEntries(titles.map((title) => [title, row[title] ?? null]))) };
    }));
    done = form.dataset.xlsxDone;
  } else {
    download(toCsv(sheets), `${name}.csv`, 'text/csv;charset=utf-8');
    done = form.dataset.csvDone;
  }
  if (failed) say([done, filled(form.dataset.partial, { count: failed })].filter(Boolean).join(' '), true);
  else say(done);
}

/** What the choices made leave to pick, and the name of the file. */
function follow() {
  const isImages = format() === 'png';
  const isCustom = lot().value === 'custom';
  form.querySelector('[data-export-what]').disabled = isImages;
  form.querySelector('[data-export-custom]').hidden = !isCustom;
  form.querySelector('[data-export-images]').hidden = !isImages;
  form.querySelector('[data-export-sheets]').hidden = isImages;
  form.querySelector('[data-export-pdf]').hidden = format() !== 'pdf';
  form.querySelector('[data-export-file]').textContent = isImages ? '' : `${fileName()}.${format()}`;
  form.querySelector('[type="submit"]').disabled = !isImages && isCustom && !pickedCategories().length;
}

/** Follows the export of the page: another one once htmx drew its part again. */
function start() {
  const drawn = document.querySelector('[data-export]');
  if (drawn === form) return;
  form = drawn;
  if (!form) return;
  // What this view was drawn from joins those opened before, by server.
  try {
    const kept = JSON.parse(sessionStorage.getItem(SHOWN_KEY) ?? '{}');
    const server = location.pathname.split('/analytics')[0];
    kept[server] = { ...kept[server], ...Object.fromEntries(JSON.parse(form.dataset.shown)) };
    sessionStorage.setItem(SHOWN_KEY, JSON.stringify(kept));
  } catch { /* storage refused: « what was shown » has nothing */ }
  form.addEventListener('change', follow);
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = form.querySelector('[type="submit"]');
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    say('');
    try {
      await run();
    } finally {
      button.removeAttribute('aria-busy');
      follow();
    }
  });
  follow();
}

start();
document.addEventListener('kotbo:added', start);
