// The tools of the text of an announcement: the marks of Discord, and the emojis
// of the bot, picked in their window for the title or for the message.
import { onPage } from 'kotbo/page';

const MARKS = {
  bold: ['**', '**'],
  italic: ['*', '*'],
  underline: ['__', '__'],
  strike: ['~~', '~~'],
  spoiler: ['||', '||'],
  code: ['`', '`'],
  codeblock: ['```\n', '\n```'],
  quote: ['> ', ''],
  link: ['[', '](https://)'],
};
const MENTIONS = { everyone: ' @everyone ', here: ' @here ' };

onPage('#announcement', (form, signal) => {
  const { title, message } = form.elements;
  const picker = document.getElementById('bc-emojis');
  const search = picker.querySelector('[data-searches-emojis]');
  const said = JSON.parse(document.querySelector('[data-broadcast]').dataset.said);

  const changed = () => form.dispatchEvent(new Event('input'));

  function insert(text) {
    message.setRangeText(text, message.selectionStart, message.selectionEnd, 'end');
    message.focus();
    changed();
  }

  /** What is selected stays so between its marks, or a word to write over. */
  function surround([before, after]) {
    const { selectionStart: start, selectionEnd: end } = message;
    const words = message.value.slice(start, end) || said.d1_dme_sample_text;
    message.setRangeText(before + words + after, start, end);
    message.focus();
    message.setSelectionRange(start + before.length, start + before.length + words.length);
    changed();
  }

  // ── Emojis ──────────────────────────────────────────────────────────────────
  let isForTitle = false;

  function find() {
    const asked = search.value.trim().toLowerCase();
    let kept = 0;
    for (const button of picker.querySelectorAll('[data-emoji]')) {
      button.hidden = ![button.dataset.key, button.dataset.name].some((name) => name.toLowerCase().includes(asked));
      kept += !button.hidden;
    }
    picker.querySelector('[data-emojis-count]').textContent = said.cns_bc_emo_count.replace('{n}', kept);
    picker.querySelector('[data-no-emoji]').hidden = kept > 0;
  }

  function open(target) {
    isForTitle = target === 'title';
    for (const name of picker.querySelectorAll('[data-emoji-target]')) name.hidden = name.dataset.emojiTarget !== target;
    search.value = '';
    find();
    picker.showModal();
  }

  search.addEventListener('input', find);
  picker.addEventListener('click', ({ target }) => {
    const emoji = target.closest('[data-emoji]')?.dataset.emoji;
    if (!emoji) return;
    // Closed first: it gives the focus back to its button.
    picker.close();
    if (isForTitle) {
      title.value += ` :${emoji}: `;
      changed();
    } else insert(` :${emoji}: `);
  });
  document.addEventListener('kotbo:replaced', ({ target }) => { if (picker.contains(target)) find(); }, { signal });

  form.addEventListener('click', ({ target }) => {
    const { mark, picksEmoji } = target.closest('button')?.dataset ?? {};
    if (picksEmoji) open(picksEmoji);
    else if (MENTIONS[mark]) insert(MENTIONS[mark]);
    else if (mark) surround(MARKS[mark]);
  });
});
