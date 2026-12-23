// A problem found by the checks, in the visitor's language. The checks write it
// in French, as the bot does: its code finds the translation, and the words
// around the values give them back. A message that isn't known stays as it is.
import { ISSUE_TEXTS } from '../../../../shared/workflow/issue_texts.js';
import { fill } from './dom.js';

const plain = (words) => words.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

export function issueText({ code, message }) {
  for (const known of ISSUE_TEXTS) {
    if (known.code !== code) continue;
    const found = new RegExp(`^${known.says.map(plain).join('(.*?)')}$`, 's').exec(message);
    if (found) return fill(known.text, Object.fromEntries(known.holes.map((hole, index) => [hole, found[index + 1]])));
  }
  return message;
}
