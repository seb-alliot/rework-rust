// A file the browser writes itself: a table for a spreadsheet, or the data as it is.

const cell = (value) => {
  const text = String(value ?? '');
  // A spreadsheet would run a text that starts like a formula.
  return `"${(/^[=+\-@\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;
};

function download(name, type, content) {
  const link = Object.assign(document.createElement('a'), { download: name, href: URL.createObjectURL(new Blob([content], { type })) });
  link.click();
  // The browser reads it after the click.
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

export function downloadCsv(name, titles, rows) {
  const lines = [titles, ...rows].map((row) => row.map(cell).join(','));
  download(`${name}.csv`, 'text/csv;charset=utf-8', `\uFEFF${lines.join('\n')}`);
}

export const downloadJson = (name, data) => download(`${name}.json`, 'application/json;charset=utf-8', JSON.stringify(data, null, 2));
