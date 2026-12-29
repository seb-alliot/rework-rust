// What an `ai_help` gives the model: what the member has under their eyes, read when
// they ask.

/** The lists read from the screen, a line each: `#place who : said`. `said`: the first
 * that isn't empty; `cites`: what names other members. */
const ON_SCREEN = {
  messages: {
    each: '.messages > li',
    place: 'header > :first-child',
    who: 'div > p > :first-child',
    said: ['.messages__text'],
    cites: '.emoji-text__mention',
  },
  // What was taken out of a copy isn't read.
  transcript: {
    each: '#transcript-entries-list > li:not(.is-gone)',
    who: '[data-actor]',
    said: ['.transcript-entry__content', '.transcript-entry__summary > [data-field]'],
    cites: '.transcript-entry__summary > b',
  },
  conversation: {
    each: '.discord-conversation__item',
    who: '.discord-message__header .discord-message__author > span',
    said: ['.discord-message__body'],
    cites: '.discord-message__mention',
  },
};

/** The `selector` of the nearest part of the page around `help` that has any. */
export function near(help, selector) {
  for (let part = help.parentElement; part; part = part.parentElement) {
    const found = part.querySelectorAll(selector);
    if (found.length) return [...found];
  }
  return [];
}

const wordsOf = (element) => element?.textContent.trim().replace(/\s+/g, ' ') ?? '';
const heldBy = (element) => (element.matches('input, textarea, select') ? element.value.trim() : wordsOf(element));

function writtenLines(help) {
  const { about } = help.dataset;
  const holder = about ? near(help, about)[0] : help.querySelector('[data-ai-lines]');
  return {
    lines: [...holder?.querySelectorAll('p') ?? []].map((line) => line.textContent.trim()),
    names: [...holder?.querySelectorAll('b') ?? []].map(wordsOf),
  };
}

function linesOnScreen(help) {
  const list = ON_SCREEN[help.dataset.rows];
  if (!list) return { lines: [], names: [] };
  const names = [];
  const lines = near(help, list.each).map((row) => {
    const who = wordsOf(row.querySelector(list.who));
    const place = list.place ? `${wordsOf(row.querySelector(list.place))} ` : '';
    const said = list.said.map((selector) => wordsOf(row.querySelector(selector))).find(Boolean) ?? '';
    names.push(who, ...[...row.querySelectorAll(list.cites)].map((cited) => wordsOf(cited).replace(/^@/, '')));
    return `${place}${who || '?'} : ${said}`;
  });
  return { lines, names };
}

function fieldLines(help) {
  return JSON.parse(help.dataset.reads ?? '[]').flatMap(([label, selector]) => {
    const held = near(help, selector).map(heldBy).filter(Boolean).join(', ');
    if (!held) return [];
    return label ? `${label} : ${held}` : held;
  });
}

export function whatIsRead(help) {
  const written = writtenLines(help);
  const shown = linesOnScreen(help);
  return {
    text: [...written.lines, ...shown.lines, ...fieldLines(help)].filter(Boolean).join('\n'),
    names: [...JSON.parse(help.dataset.names ?? '[]'), ...written.names, ...shown.names],
  };
}
