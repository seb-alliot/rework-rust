// What a report sends to the model: its figures as text, the members replaced by [M1],
// [M2]… Their names come back into the answer here, in the browser: those the report knows
// never leave for the provider.
import { reportToText } from './text.js';

const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function memberNames(report, others) {
  const items = report.lists.flatMap((section) => section.items).filter((item) => item.mention?.startsWith('<@') && !item.mention.startsWith('<@&'));
  // A pair has two names in one label, « a · b », and two mentions.
  const listed = items.flatMap((item) => (item.mention.includes(' · ') ? item.label.split(' · ') : [item.label]));
  const cited = Object.entries(report.refs ?? {}).filter(([, mention]) => /^<@\d/.test(mention)).map(([name]) => name);
  return [...listed, ...cited, ...others];
}

/** Each name replaced by [M1], [M2]…; `restore` puts them back in an answer. */
export function withoutNames(source, members) {
  // The longest first: « Alex » mustn't be taken from « Alexis ».
  const names = [...new Set(members.filter((name) => name?.trim()))].sort((a, b) => b.length - a.length);
  let text = source;
  names.forEach((name, index) => {
    text = text.replace(new RegExp(`(?<![\\p{L}\\p{N}_])${escaped(name)}(?![\\p{L}\\p{N}_])`, 'gu'), () => `[M${index + 1}]`);
  });
  const restore = (answer) => answer.replace(/\[M(\d+)\]/g, (mark, number) => names[Number(number) - 1] ?? mark);
  return { text, restore };
}

/** `members`: the names the question gives, besides those of the report. */
export function digestOf(question, report, members = []) {
  // Without the mentions: the text keeps the readable names, replaced next.
  const plain = { ...report, refs: {}, lists: report.lists.map((section) => ({ ...section, items: section.items.map((item) => ({ ...item, mention: undefined })) })) };
  return withoutNames(reportToText(question, plain), memberNames(report, members));
}
