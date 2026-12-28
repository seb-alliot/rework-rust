// The member and the channel a sentence names.
import { KNOWN, normalize } from './spelling.js';
import { STOP } from './vocabulary.js';

const MEMBER_WORD = /(?:^|\s)(?:@|(?:de|d'|of|by|from|par|pour|for)\s+@?)([a-z0-9_.]{3,32})(?=\s|$)/;

/**
 * The name a sentence seems to point at (« messages de Léa »): a word neither
 * the vocabulary nor the names of the views know. The caller checks it against
 * the members before using it.
 */
export function memberMention(text, titles = new Set()) {
  const word = normalize(text).match(MEMBER_WORD)?.[1];
  if (!word || KNOWN.has(word) || titles.has(word) || STOP.has(word) || /^\d+$/.test(word)) return null;
  return word;
}

/**
 * The channel the sentence names (« dans #général », « sur le salon aide »). A
 * name alone isn't enough: « chat » or « annonces » are ordinary words too.
 */
export function channelMention(text, channels) {
  const flat = (value) => normalize(value).replace(/[-_]+/g, ' ').replace(/\s+/g, ' ');
  const q = flat(text);
  let best = null;
  for (const channel of channels) {
    const name = flat(channel.name).replace(/[^\p{L}\p{N} ]/gu, '').trim();
    if (name.length < 3 || (best && flat(best.name).length >= name.length)) continue;
    const pattern = new RegExp(`(?:#|\\b(?:dans|sur|in|on|salon|channel)(?: (?:le|la|les|the))?(?: (?:salon|channel))? #?)${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?= |$|[?!.,;:])`);
    if (pattern.test(q)) best = channel;
  }
  return best;
}
