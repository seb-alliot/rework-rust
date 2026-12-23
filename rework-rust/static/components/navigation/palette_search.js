// How well a row of the palette answers what is typed, as `paletteSearch.ts`. A
// row: `{ label, about, group, words }`, all but `label` as `normalize` writes them.
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr' : 'en';

export const normalize = (value) => value.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').trim();

const splitWords = (value) => value.split(/[\s›>/'(),.:;-]+/).filter(Boolean);
/** A page comes before its tabs. */
export const isTab = ({ label }) => label.includes('›');

function tokenScore({ about, group, words }, label, labelWords, token) {
  if (label.startsWith(token)) return 100;
  if (labelWords.some((word) => word.startsWith(token))) return 80;
  if (label.includes(token)) return 40;
  if (about.includes(token) || group.includes(token)) return 20;
  if (splitWords(words).some((word) => word.startsWith(token))) return 15;
  return 0;
}

/** Every word typed must find its place, in any order; the whole is tried first. */
export function score(row, asked) {
  const label = normalize(row.label);
  const labelWords = splitWords(label);
  let value = tokenScore(row, label, labelWords, asked);
  const tokens = asked.split(/\s+/).filter(Boolean);
  if (value === 0 && tokens.length > 1) {
    const parts = tokens.map((token) => tokenScore(row, label, labelWords, token));
    if (parts.includes(0)) return 0;
    value = Math.round(parts.reduce((sum, part) => sum + part, 0) / tokens.length);
  }
  return value > 0 && !isTab(row) ? value + 10 : value;
}

/** Letters added, missing, replaced or swapped between two short words. */
function editDistance(a, b) {
  const row = Array.from({ length: b.length + 1 }, (_, i) => i);
  let before = [];
  for (let i = 1; i <= a.length; i++) {
    const above = [...row];
    let previous = row[0];
    row[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const current = row[j];
      row[j] = Math.min(row[j] + 1, row[j - 1] + 1, previous + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) row[j] = Math.min(row[j], before[j - 2] + 1);
      previous = current;
    }
    before = above;
  }
  return row[b.length];
}

/** Once nothing answers: a mistake is allowed, two from six letters. */
export function fuzzyScore({ label }, asked) {
  if (asked.length < 3) return 0;
  const tolerance = asked.length >= 6 ? 2 : 1;
  const compact = asked.replace(/[\s-]+/g, '');
  const words = splitWords(normalize(label));
  const candidates = [...words.map((word) => word.slice(0, asked.length)), words.join('').slice(0, compact.length)];
  const best = Math.min(...candidates.map((word) => editDistance(compact, word)));
  return best <= tolerance ? 10 - best : 0;
}

const wordSets = new Map();

/** The words written on the page `path`, by the longest address of `index` over it. */
function wordsOn(index, path) {
  let best = '';
  for (const route of Object.keys(index)) {
    if ((path === route || path.startsWith(`${route}/`)) && route.length > best.length) best = route;
  }
  if (!best) return undefined;
  if (!wordSets.has(best)) wordSets.set(best, new Set(index[best][LANGUAGE].split(' ').filter(Boolean)));
  return wordSets.get(best);
}

/** For what is written on a page and neither in its name nor in its words. */
export function contentScore(index, path, asked) {
  const words = asked.length < 3 ? undefined : wordsOn(index, path);
  const tokens = asked.split(/\s+/).filter(({ length }) => length >= 2);
  if (!words || !tokens.length) return 0;
  let total = 0;
  for (const token of tokens) {
    if (words.has(token)) total += 9;
    else if ([...words].some((word) => word.startsWith(token))) total += 6;
    else return 0;
  }
  return Math.round(total / tokens.length);
}
