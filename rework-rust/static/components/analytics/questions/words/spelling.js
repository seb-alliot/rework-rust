// What a word is worth once its typos are forgiven.
import { INTENT_WORDS, KEYWORDS, STOP } from './vocabulary.js';

export const normalize = (value) => value.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').trim();

const splitWords = (value) => value.split(/[\s›>/'(),.:;-]+/).filter(Boolean);

function editDistance(a, b) {
  const row = Array.from({ length: b.length + 1 }, (_, i) => i);
  let before = [];
  for (let i = 1; i <= a.length; i += 1) {
    const above = [...row];
    let previous = row[0];
    row[0] = i;
    for (let j = 1; j <= b.length; j += 1) {
      const current = row[j];
      row[j] = Math.min(row[j] + 1, row[j - 1] + 1, previous + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) row[j] = Math.min(row[j], before[j - 2] + 1);
      previous = current;
    }
    before = above;
  }
  return row[b.length];
}

/** How close `q` is to a word of `label`, a typo or two away; 0 when it isn't. */
export function fuzzyScore(label, q) {
  if (q.length < 3) return 0;
  const tolerance = q.length >= 6 ? 2 : 1;
  const compact = q.replace(/[\s-]+/g, '');
  const words = splitWords(normalize(label));
  const candidates = [...words.map((word) => word.slice(0, q.length)), words.join('').slice(0, compact.length)];
  const best = Math.min(...candidates.map((word) => editDistance(compact, word.replace(/[\s-]+/g, ''))));
  return best <= tolerance ? 10 - best : 0;
}

const VOCABULARY = [...new Set([INTENT_WORDS, ...Object.values(KEYWORDS), ...STOP, 'pourquoi serveur depuis entre past'].join(' ').split(/\s+/))];
export const KNOWN = new Set(VOCABULARY);

/** « messsages » and « mesages » are the same: doubled letters don't count. */
const undouble = (word) => word.replace(/(.)\1+/g, '$1');

/** A misspelt word brought back to the closest known one; a short one, or one too far, stays as it is. */
export function correct(word, titles) {
  if (word.length < 4 || KNOWN.has(word) || titles.has(word)) return word;
  let best = word;
  let bestDistance = (word.length >= 7 ? 2 : 1) + 1;
  for (const candidate of VOCABULARY) {
    if (candidate.length < 3 || Math.abs(candidate.length - word.length) > 2) continue;
    const distance = Math.min(editDistance(word, candidate), editDistance(undouble(word), undouble(candidate)));
    // At the same distance, the same first letter wins: typos are rare there.
    if (distance < bestDistance || (distance === bestDistance && best[0] !== word[0] && candidate[0] === word[0])) {
      best = candidate;
      bestDistance = distance;
    }
  }
  return best;
}
