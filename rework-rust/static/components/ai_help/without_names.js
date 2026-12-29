// The members of a text sent to a model, replaced by [M1], [M2]… Their names come back
// into the answer here, in the browser: those the page knows never leave for the provider.
const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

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
