// A scale, taken away as a file.
import { saveFile } from 'kotbo/save-file';
import { downloadSheet } from 'kotbo/xlsx';

export const fileName = (table) => `kotbo_tableau_${table.name.toLowerCase()}`;
export function exportSheet(table, say) {
  const rows = table.tiers.map((tier) => ({
    [say('sc_xlsx_table')]: table.name,
    [say('sc_xlsx_tier')]: `T${tier.level}`,
    [say('sc_xlsx_action')]: tier.action,
    [say('sc_xlsx_duration')]: tier.durationSeconds || 'N/A',
    [say('sc_xlsx_custom_reason')]: tier.customReason || '',
  }));
  downloadSheet(fileName(table), `${say('sc_xlsx_table')} ${table.name}`, rows);
}
export function exportCsv(table, say) {
  const quoted = (value) => `"${String(value).replace(/"/g, '""')}"`;
  const rows = [['sc_xlsx_table', 'sc_xlsx_tier', 'sc_xlsx_action', 'sc_xlsx_duration', 'sc_xlsx_custom_reason'].map((key) => say(key)).join(',')];
  for (const tier of table.tiers) rows.push([table.name, `T${tier.level}`, tier.action, tier.durationSeconds || '', tier.customReason || ''].map(quoted).join(','));
  saveFile(`${fileName(table)}.csv`, `\uFEFF${rows.join('\n')}`, 'text/csv;charset=utf-8;');
}
export const exportJson = (table) => saveFile(`${fileName(table)}.json`, JSON.stringify(table, null, 2), 'text/json;charset=utf-8');
