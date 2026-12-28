// One style for the names of the channels, as `ChannelNames.svelte` and
// `channelName.ts`: the new name of each is shown beside its own, and the server has the
// bot rename those picked.
import { confirms, notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

/** Where the letters (a, then A) and the digits start in the alphabets of Unicode. */
const FONTS = { bold: [0x1d5ee, 0x1d5d4, 0x1d7ec], mono: [0x1d68a, 0x1d670, 0x1d7f6] };

function inFont(text, font) {
  if (!FONTS[font]) return text;
  const [lower, upper, digit] = FONTS[font];
  return text.replace(/[a-zA-Z0-9]/g, (letter) => {
    const code = letter.charCodeAt(0);
    if (letter >= 'a') return String.fromCodePoint(lower + code - 97);
    return String.fromCodePoint(letter >= 'A' ? upper + code - 65 : digit + code - 48);
  });
}

/** Without an emoji written, a channel keeps its own; without any, no separator. */
function styled(name, { emoji, separator, font }) {
  // A font put before is taken off first.
  const [, lead, base] = /^([^\p{L}\p{N}]*)(.*)$/su.exec(name.normalize('NFKC'));
  if (!base) return name;
  const own = /\p{Extended_Pictographic}(\uFE0F|\u200D\p{Extended_Pictographic})*/u.exec(lead)?.[0] ?? '';
  const shown = emoji.trim() || own;
  return [...((shown ? shown + separator : '') + inFont(base, font))].slice(0, 100).join('');
}

onPage('[data-channel-names]', (page, signal) => {
  const form = page.querySelector('[data-renames]');
  const applies = page.querySelector('[data-applies]');
  const putsBack = page.querySelector('[data-puts-back]');
  const texts = page.dataset;
  const most = Number(texts.most);

  const picked = new Set();
  /** The names the last renaming replaced: `{id, name}`. */
  let previous = [];
  /** What becomes `previous` once the names sent are taken. */
  let replaced = [];
  let isBusy = false;

  const boxes = () => [...page.querySelectorAll('#channel-names-list input')];
  const partOf = (box, part) => box.closest('label').querySelector(part);
  const style = () => ({
    emoji: page.querySelector('[data-emoji]').value,
    separator: page.querySelector('[data-separator]').value,
    font: page.querySelector('[name="font"]:checked').value,
  });

  /** Every channel, with the name it has and the one it would take. */
  function channels() {
    const chosen = style();
    return boxes().map((box) => {
      const name = partOf(box, '[data-name]').textContent;
      return { box, id: box.value, name, next: styled(name, chosen) };
    });
  }
  const changes = () => channels().filter(({ id, name, next }) => picked.has(id) && next !== name);

  function draw() {
    for (const { box, id, name, next } of channels()) {
      box.checked = picked.has(id);
      box.disabled = picked.size >= most && !picked.has(id);
      partOf(box, '[data-next]').textContent = next === name ? '' : next;
    }
    const count = changes().length;
    applies.textContent = texts.apply.replace('{count}', count);
    applies.disabled = isBusy || count === 0;
    putsBack.hidden = previous.length === 0;
    putsBack.disabled = isBusy;
    page.querySelector('[data-hard-to-read]').hidden = style().font === 'normal';
  }

  const hidden = (name, value) => Object.assign(document.createElement('input'), { type: 'hidden', name, value });

  /** Sends `names`; `before`: those to put back once it is done. */
  function rename(names, before) {
    replaced = before;
    form.querySelector('[data-sent]').replaceChildren(...names.flatMap(({ id, name }) => [hidden('channel', id), hidden(`name_${id}`, name)]));
    isBusy = true;
    draw();
    form.requestSubmit();
  }

  page.addEventListener('input', ({ target }) => {
    if (target.closest('#channel-names-list')) {
      if (target.checked) picked.add(target.value);
      else picked.delete(target.value);
    }
    draw();
  });
  page.querySelector('[data-picks-all]').addEventListener('click', () => {
    picked.clear();
    for (const box of boxes().slice(0, most)) picked.add(box.value);
    draw();
  });
  page.querySelector('[data-picks-none]').addEventListener('click', () => {
    picked.clear();
    draw();
  });
  applies.addEventListener('click', async () => {
    const asked = changes();
    if (!await confirms({ title: texts.question, description: texts.about.replace('{count}', asked.length) })) return;
    rename(asked.map(({ id, next }) => ({ id, name: next })), asked.map(({ id, name }) => ({ id, name })));
  });
  putsBack.addEventListener('click', () => rename(previous, []));

  form.addEventListener('kotbo:renamed', ({ detail: { text, tone } }) => {
    previous = replaced;
    notices[tone](text);
  });
  form.addEventListener('htmx:afterRequest', () => {
    isBusy = false;
    draw();
  });
  // The channels, with the names they have now.
  document.addEventListener('kotbo:replaced', ({ target }) => { if (target.id === 'channel-names-list') draw(); }, { signal });
  draw();
});
