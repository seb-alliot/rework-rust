// A file the browser writes itself: a table for a spreadsheet, or the data as it is.
import { saveFile } from 'kotbo/save-file';

const cell = (value) => {
  const text = String(value ?? '');
  // A spreadsheet would run a text that starts like a formula.
  return `"${(/^[=+\-@\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;
};

export function downloadCsv(name, titles, rows) {
  const lines = [titles, ...rows].map((row) => row.map(cell).join(','));
  saveFile(`${name}.csv`, `\uFEFF${lines.join('\n')}`, 'text/csv;charset=utf-8');
}

export const downloadJson = (name, data) => saveFile(`${name}.json`, JSON.stringify(data, null, 2), 'application/json;charset=utf-8');
