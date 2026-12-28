// The dates a question names.

const MONTHS_FR = ['janvier', 'fevrier', 'mars', 'avril', 'mai', 'juin', 'juillet', 'aout', 'septembre', 'octobre', 'novembre', 'decembre'];
const MONTHS_EN = ['january', 'february', 'march', 'april', 'may', 'june', 'july', 'august', 'september', 'october', 'november', 'december'];
const MONTH_NAMES = [...MONTHS_FR, ...MONTHS_EN].join('|');
const monthIndex = (name) => Math.max(MONTHS_FR.indexOf(name), MONTHS_EN.indexOf(name));

const pad = (n) => String(n).padStart(2, '0');
const stamp = (d, endOfDay = false) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${endOfDay ? '23:59' : '00:00'}`;
const span = (from, to) => ({ start: stamp(from), end: stamp(to, true) });
/** Up to the last day of the month, today at most. */
const monthRange = (year, month, now) => {
  const last = new Date(year, month + 1, 0);
  return span(new Date(year, month, 1), last > now ? now : last);
};

/**
 * The periods no preset says: a month, a week or given days. `raw` is the
 * sentence normalized, before its spelling is corrected.
 */
export function parseRange(raw, now = new Date()) {
  const between = raw.match(new RegExp(`\\b(?:du|from(?: the)?|entre|between) (\\d{1,2})(?:er|st|nd|rd|th)? (?:au|to|and|et|a) (?:the )?(\\d{1,2})(?:er|st|nd|rd|th)?(?: (?:of )?(${MONTH_NAMES})(?: (20\\d\\d))?)?\\b`));
  if (between) {
    const [from, to] = [Number(between[1]), Number(between[2])];
    let year = between[4] ? Number(between[4]) : now.getFullYear();
    let month = between[3] ? monthIndex(between[3]) : now.getMonth();
    // With no month said, the days asked can't be in the future.
    if (!between[3] && new Date(year, month, to) > now) month -= 1;
    if (month < 0) { month = 11; year -= 1; }
    if (from >= 1 && from <= to && to <= new Date(year, month + 1, 0).getDate()) return span(new Date(year, month, from), new Date(year, month, to));
  }
  const named = raw.match(new RegExp(`(?:^| )(in |during |for |of |en |de |d'|au mois de |mois de )?(${MONTH_NAMES})(?: (20\\d\\d))?\\b`));
  // « may » is a verb too: it needs a preposition before.
  if (named && (named[2] !== 'may' || named[1])) {
    const month = monthIndex(named[2]);
    const year = named[3] ? Number(named[3]) : month <= now.getMonth() ? now.getFullYear() : now.getFullYear() - 1;
    return monthRange(year, month, now);
  }
  if (/\b(semaine derniere|la semaine passee|last week)\b/.test(raw)) {
    const monday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7) - 7);
    return span(monday, new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 6));
  }
  if (/\b(mois dernier|le mois passe|last month)\b/.test(raw)) return monthRange(now.getFullYear(), now.getMonth() - 1, now);
  if (/\b(annee derniere|l'annee passee|last year)\b/.test(raw)) return span(new Date(now.getFullYear() - 1, 0, 1), new Date(now.getFullYear() - 1, 11, 31));
  if (/\b(hier|yesterday)\b/.test(raw)) {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    return span(day, day);
  }
  return null;
}
