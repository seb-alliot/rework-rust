// A free sentence searched in the statistics, without any language model: the
// period, the measure and the question « who / which channel » are spotted,
// then the views are ranked on their name and their synonyms. Misspelt words
// are first brought back to the known vocabulary. The words are those the
// members write: French and English.

import { parseAlert } from './words/alerts.js';
import { parseRange } from './words/dates.js';
import { correct, fuzzyScore, normalize } from './words/spelling.js';
import { KEYWORDS, METRICS, PERIODS, STOP } from './words/vocabulary.js';

/** `titles`: the words of the views shown, not to be « corrected ». */
export function parseStatQuery(text, titles = new Set(), now = new Date()) {
  const raw = normalize(text).replace(/[?!.,;:]/g, ' ').replace(/-/g, ' ').replace(/\s+/g, ' ').trim();
  let q = normalize(text)
    .replace(/[?!.,;:]/g, ' ')
    .replace(/-/g, ' ')
    .replace(/\s+/g, ' ')
    .replace(/[a-z]+/g, (word) => correct(word, titles))
    // « moi » is a real word: only what precedes it gives « mois » away.
    .replace(/\b(\d+|ce|le) moi\b/g, '$1 mois')
    .trim();
  const daily = /\b(par jour|chaque jour|quotidien\w*|journalier\w*|per day|a day|daily|each day)\b/;
  const perDay = daily.test(q);
  q = q.replace(daily, ' ');
  const whyAsk = /\b(pourquoi|why|cause\w*|raisons?|expliqu\w*)\b/;
  const why = whyAsk.test(q);
  q = q.replace(whyAsk, ' ');
  const versus = /\b(vs|versus|compar\w*|par rapport a?|contre)\b/;
  const compare = versus.test(q);
  let period = null;
  for (const [preset, pattern] of PERIODS) {
    if (!pattern.test(q)) continue;
    period = preset;
    q = q.replace(pattern, ' ');
    break;
  }
  if (!period) {
    // « 2 semaines », « 6 mois »: the smallest period offered that covers them.
    const custom = q.match(/\b(\d+) (jours?|days?|semaines?|weeks?|mois|months?|ans?|years?)\b/);
    if (custom) {
      const unit = custom[2];
      const span = Number(custom[1]) * (/^(sem|week)/.test(unit) ? 7 : /^(mois|month)/.test(unit) ? 30 : /^(an|year)/.test(unit) ? 365 : 1);
      period = ['1', '7', '30', '90', '365'].find((p) => Number(p) >= span) ?? '365';
      q = q.replace(custom[0], ' ');
    }
  }
  const metric = METRICS.find(([, pattern]) => pattern.test(q))?.[0] ?? null;
  const asksRank = /\b(qui|who|top|meilleurs?|le plus|les plus|most|classement|quel(le)?s? (salons?|membres?))\b/.test(q);
  const asksChannel = /\b(salons?|channels?)\b/.test(q);
  const rankMatch = q.match(/\btop (\d{1,3})\b|\b(\d{1,3}) (?:premiers?|meilleurs?|plus|best|most|first)\b|\b(\d{1,3}) ?(?:e|eme|er|st|nd|rd|th)\b|\b(?:les|le|the) (\d{1,3}) (?:membres?|members?|salons?|channels?|users?)\b/);
  const rankSize = rankMatch ? Number(rankMatch[1] ?? rankMatch[2] ?? rankMatch[3] ?? rankMatch[4]) : 0;
  const topN = rankSize >= 1 ? Math.min(25, rankSize) : null;
  const top = asksRank || topN ? (asksChannel ? 'channels' : 'members') : null;
  const words = q.split(/[\s']+/).filter((w) => w.length > 1 && !STOP.has(w));
  // « Who left after a mention? »: what follows an @everyone, an @here, a role. Read on the
  // sentence as written: the spelling would turn « suite » into « site ».
  const mentionImpact = /\b(mention\w*|pings?|everyone)\b/.test(raw) && /\b(apres|suite|effet|impact|after|effect|depart\w*|parti\w*|quitte\w*|leave\w*|left)\b/.test(raw);
  return { mentionImpact, period, range: parseRange(raw, now), alert: parseAlert(raw), metric, top, topN, perDay, why, compare, words };
}

/** The words of the names of the views and of the categories. */
export function titleWords(views) {
  return new Set(views.flatMap((v) => normalize(`${v.title} ${v.section}`).split(/[\s']+/)));
}

/** The view each measure leads to. */
const METRIC_VIEW = {
  messages: 'messages', voiceMinutes: 'voice', activeMembers: 'members', joined: 'growth', left: 'growth', netJoins: 'growth',
};

/** Words that say a measure or a « who »: not enough to point at one view. */
const GENERIC = /^(salons?|channels?|membres?|members?|messages?|vocal\w*|voice|actifs?|active|activite|temps|time)$/;

/**
 * The view the question is about, or null when nothing is recognized. A view
 * named by its title (« commandes », « tickets ») comes before the measure;
 * the measure and the ranking come before mere synonyms.
 */
export function targetView(text, views) {
  const { metric, top, period, range, perDay, why, compare, words, mentionImpact } = parseStatQuery(text, titleWords(views));
  if (mentionImpact && views.some((view) => view.id === 'responses')) return 'responses';
  const stems = words.filter((w) => w.length > 3 && !GENERIC.test(w)).map((w) => w.replace(/[sx]$/, ''));
  // Several titles may hold the word (the « health » of the channels or of the server): the ranking decides.
  const named = searchViews(text, views, views.length).find((v) => normalize(v.title).split(/[\s']+/).some((w) => !GENERIC.test(w) && stems.some((s) => w.startsWith(s))));
  if (named) return named.id;
  // Joins and leaves aren't ranked: « who left » stays a question of growth.
  if (top && metric !== 'joined' && metric !== 'left' && metric !== 'netJoins') return top;
  if (metric) return METRIC_VIEW[metric];
  return searchViews(text, views, 1)[0]?.id ?? (period || range || perDay || why || compare ? 'overview' : null);
}

/** The average, the highest day and the lowest; null under two days. */
export function summarizeDays(days) {
  if (days.length < 2) return null;
  const sorted = [...days].sort((a, b) => b.value - a.value);
  return { average: days.reduce((sum, d) => sum + d.value, 0) / days.length, best: sorted[0], low: sorted.at(-1) };
}

export function searchViews(text, views, limit = 6) {
  const { words } = parseStatQuery(text, titleWords(views));
  if (words.length === 0) return [];
  return views
    .map((view) => {
      const title = normalize(view.title);
      const known = `${title} ${normalize(view.section)} ${KEYWORDS[view.id] ?? ''}`.split(/[\s']+/);
      let total = 0;
      for (const word of words) {
        // « départ » must find « departs »: compared without the mark of the plural.
        const stem = word.length > 3 ? word.replace(/[sx]$/, '') : word;
        if (title.split(/\s+/).some((w) => w.startsWith(stem))) total += 30;
        else if (known.some((w) => w.startsWith(stem))) total += 20;
        else total += Math.max(0, ...known.map((label) => fuzzyScore(label, word)));
      }
      return { view, total };
    })
    .filter((r) => r.total > 0)
    .sort((a, b) => b.total - a.total)
    .slice(0, limit)
    .map((r) => r.view);
}
