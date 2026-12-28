// What a cell of another bot means here: a type, a member, a duration, a date.
const TYPES = {
  warn: 'WARN', warning: 'WARN', avertissement: 'WARN', avertir: 'WARN',
  kick: 'KICK', expulsion: 'KICK', expulser: 'KICK',
  mute: 'TIMEOUT', timeout: 'TIMEOUT', tempmute: 'TIMEOUT', temporarymute: 'TIMEOUT',
  tempban: 'TEMP_BAN', temporaryban: 'TEMP_BAN',
  ban: 'BAN', banned: 'BAN', permban: 'BAN', permanentban: 'BAN', bannissement: 'BAN',
  softban: 'SOFTBAN',
};
export const typeOf = (raw) => (raw === null || raw === undefined ? null : TYPES[String(raw).toLowerCase().trim().replace(/[\s_-]+/g, '')] ?? null);
export const snowflakeOf = (raw) => (raw === null || raw === undefined ? null : String(raw).match(/\d{17,20}/)?.[0] ?? null);
const UNITS = {
  s: 1, sec: 1, secs: 1, second: 1, seconds: 1, seconde: 1, secondes: 1,
  m: 60, min: 60, mins: 60, minute: 60, minutes: 60,
  h: 3600, hr: 3600, hrs: 3600, hour: 3600, hours: 3600, heure: 3600, heures: 3600,
  d: 86400, day: 86400, days: 86400, j: 86400, jour: 86400, jours: 86400,
  w: 604800, week: 604800, weeks: 604800, semaine: 604800, semaines: 604800,
};
export function secondsOf(raw) {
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
export function dateOf(raw) {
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
