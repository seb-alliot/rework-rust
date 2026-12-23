// A text as Discord shows it: titles, lists, quotes, code, bold, links, emojis.
// It is built node by node: nothing written in it is read as HTML.

const made = (name, ...content) => {
  const element = document.createElement(name);
  element.append(...content);
  return element;
};

function link(address, content) {
  const anchor = made('a', content);
  Object.assign(anchor, { href: address, target: '_blank', rel: 'noopener noreferrer' });
  return anchor;
}

function emoji(moves, name, id) {
  return Object.assign(new Image(), {
    crossOrigin: 'anonymous',
    src: `https://cdn.discordapp.com/emojis/${id}.${moves ? 'gif' : 'webp'}?size=48`, alt: `:${name}:`, title: `:${name}:`, className: 'discord-markdown__emoji',
  });
}

// The first one that matches the earliest wins; what they hold is read again,
// but for code.
const INLINE = [
  [/`([^`\n]+)`/, ([, code]) => made('code', code)],
  [/\*\*([^]+?)\*\*(?!\*)/, ([, text]) => made('strong', inline(text))],
  [/__([^]+?)__(?!_)/, ([, text]) => made('u', inline(text))],
  [/~~([^]+?)~~/, ([, text]) => made('s', inline(text))],
  [/\|\|([^]+?)\|\|/, ([, text]) => made('mark', inline(text))],
  [/\*(?!\s)([^*\n]+?)\*/, ([, text]) => made('em', inline(text))],
  [/(?<!\w)_(?!\s)([^_\n]+?)_(?!\w)/, ([, text]) => made('em', inline(text))],
  [/\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/, ([, text, address]) => link(address, inline(text))],
  [/https?:\/\/[^\s<>]+[^\s<>.,;:!?)'"]/, ([address]) => link(address, address)],
  [/<(a?):(\w+):(\d+)>/, ([, moves, name, id]) => emoji(moves, name, id)],
  [/<(@[!&]?|#)\d+>|@(?:everyone|here)/, ([tag, kind]) => made('b', kind ? (kind === '#' ? '#…' : '@…') : tag)],
];

function inline(text) {
  const content = document.createDocumentFragment();
  let rest = text;
  while (rest) {
    let first;
    for (const [pattern, draw] of INLINE) {
      const match = pattern.exec(rest);
      if (match && (!first || match.index < first.match.index)) first = { match, draw };
    }
    if (!first) break;
    content.append(rest.slice(0, first.match.index), first.draw(first.match));
    rest = rest.slice(first.match.index + first.match[0].length);
  }
  content.append(rest);
  return content;
}

const LIST = /^(\s*)(?:[-*]|\d+\.)\s+(.*)$/;

/** The lines from `start` that follow one another in `matches`. */
function taken(lines, start, matches) {
  let end = start;
  while (end < lines.length && matches(lines[end])) end += 1;
  return lines.slice(start, end);
}

function blocks(text) {
  const content = document.createDocumentFragment();
  const lines = text.split('\n');
  for (let at = 0; at < lines.length;) {
    const line = lines[at];
    const title = /^(#{1,3})\s+(.+)$/.exec(line);
    if (title) {
      const heading = made('p', inline(title[2]));
      heading.className = `discord-markdown__title discord-markdown__title--${title[1].length}`;
      content.append(heading);
      at += 1;
    } else if (/^-#\s+\S/.test(line)) {
      const small = made('p', inline(line.replace(/^-#\s+/, '')));
      small.className = 'discord-markdown__subtext';
      content.append(small);
      at += 1;
    } else if (/^>\s/.test(line)) {
      const quoted = taken(lines, at, (one) => /^>\s/.test(one));
      content.append(made('blockquote', blocks(quoted.map((one) => one.slice(2)).join('\n'))));
      at += quoted.length;
    } else if (LIST.test(line)) {
      const items = taken(lines, at, (one) => LIST.test(one));
      const isNumbered = /^\s*\d/.test(line);
      const list = made(isNumbered ? 'ol' : 'ul', ...items.map((one) => {
        const [, indent, words] = LIST.exec(one);
        const item = made('li', inline(words));
        if (indent.length > 1) item.className = 'is-nested';
        return item;
      }));
      if (isNumbered) list.start = Number.parseInt(line, 10);
      content.append(list);
      at += items.length;
    } else {
      content.append(made('p', line ? inline(line) : document.createElement('br')));
      at += 1;
    }
  }
  return content;
}

/** The elements of `text`, a Discord message. */
export function markdownOf(text) {
  const content = document.createDocumentFragment();
  text.split(/```(?:[\w-]+\n)?([^]*?)```/).forEach((part, index) => {
    if (index % 2) content.append(made('pre', part.replace(/^\n|\n$/g, '')));
    else if (part) content.append(blocks(index ? part.replace(/^\n/, '') : part));
  });
  return content;
}

// Stands for an element in the text, while its marks are read.
const HOLDER = /[\uE000-\uF8FF]/g;

/** Reads again a text the server wrote with its mentions and emojis in it. */
export function readMarkdown(element) {
  const kept = [];
  const source = element.firstElementChild ?? element;
  const text = [...source.childNodes].map((node) => (node.nodeType === Node.TEXT_NODE ? node.data.replace(HOLDER, '') : String.fromCharCode(0xE000 + kept.push(node) - 1))).join('');
  const content = markdownOf(text);
  const walker = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
  const texts = [];
  while (walker.nextNode()) texts.push(walker.currentNode);
  for (const node of texts) {
    const parts = node.data.split(/([\uE000-\uF8FF])/);
    if (parts.length > 1) node.replaceWith(...parts.map((part) => kept[part.charCodeAt(0) - 0xE000] ?? part));
  }
  element.replaceChildren(content);
  element.classList.add('discord-markdown');
}
