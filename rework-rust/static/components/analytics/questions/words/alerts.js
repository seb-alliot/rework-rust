// The alert a sentence asks for.
import { METRICS } from './vocabulary.js';

const ALERT_TRIGGER = /\b(previens( moi)?|prevenez( moi)?|alerte( moi)?|alertez( moi)?|notifie( moi)?|avertis( moi)?|alert me|notify me|warn me|let me know|tell me)\b/;
const ALERT_WHEN = /\b(si|quand|lorsque|des que|if|when|as soon as|once)\b/;

/**
 * « Tell me if the leaves exceed 10 a day »: the intent, the measure and the
 * threshold. Read in the sentence as written: correcting its spelling could
 * turn « know » into « now ».
 */
export function parseAlert(raw) {
  if (!ALERT_TRIGGER.test(raw) || !ALERT_WHEN.test(raw)) return null;
  const number = raw.match(/(\d+(?:[.,]\d+)?)/);
  const value = number ? Number(number[1].replace(',', '.')) : null;
  let condition = null;
  if (/\b(depass\w*|au dessus|plus de|exceed\w*|more than|above|over|atteint\w*|reach\w*)\b/.test(raw)) condition = 'above';
  else if (/\b(moins de|en dessous|sous|under|below|less than|fewer than)\b/.test(raw)) condition = 'below';
  else if (/\b(baiss\w*|chut\w*|diminu\w*|recul\w*|drop\w*|fall\w*|fell|decreas\w*|declin\w*)\b/.test(raw)) condition = 'drop_pct';
  else if (/\b(hauss\w*|augment\w*|monte\w*|grimp\w*|explos\w*|rise\w*|rose|increas\w*|grow\w*|spike\w*)\b/.test(raw)) condition = 'rise_pct';
  if (!condition) return null;
  const relative = condition === 'drop_pct' || condition === 'rise_pct';
  // An absolute threshold without a number means nothing; a variation without one is 30 %.
  if (value === null && !relative) return null;
  const threshold = Math.max(1, Math.min(relative ? 99 : 1_000_000, value ?? 30));
  const found = METRICS.find(([, pattern]) => pattern.test(raw))?.[0];
  const metric = /\b(sanction\w*|bans?|banned|bannis?)\b/.test(raw)
    ? 'sanctions'
    : /\b(sans reponse|unanswered|no repl\w*)\b/.test(raw)
      ? 'unansweredRate'
      : ({ messages: 'messages', voiceMinutes: 'voiceMinutes', activeMembers: 'activeMembers', joined: 'joins', left: 'leaves', netJoins: 'netJoins' })[found ?? 'messages'];
  const window = /\b(par heure|per hour|hourly|chaque heure)\b/.test(raw)
    ? 'hour'
    : /\b(par semaine|per week|weekly|hebdo\w*)\b/.test(raw)
      ? 'week'
      : /\b(par jour|per day|daily|quotidien\w*)\b/.test(raw)
        ? 'day'
        : relative ? 'week' : 'day';
  return { metric, condition, threshold, window };
}
