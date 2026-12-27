// The lists of channels of this server, shown as Discord groups them:
// `channel_select.js` takes the place of `search_select.js` and `multi_select.js` as
// soon as all they offer is a channel or a category of the server, and of the native
// lists marked `data-channel-list`. The words and the icons are those of
// `<template id="channel-select-parts">`, in `layouts/dashboard.html`.
import { start } from 'kotbo/channel-select';

const CHANNEL = /^(?:<#)?\d{17,20}>?$/;
const MARK = /^(?:#\s?|(?:🔊|💬|📷|🧵|📢|📁)\s)/u;
const MARKS = { voice: '🔊 ', forum: '💬 ', media: '📷 ', thread: '🧵 ', announcement: '📢 ', category: '' };

const offered = (select) => [...select.options].filter((option) => option.value);
const parts = () => document.getElementById('channel-select-parts');

let asked;
let unnamed = 0;
/** The channels of the server by id and by mention, asked once for the page. */
function serverChannels() {
  asked ??= fetch(`/api/dashboard/guilds/${document.body.dataset.guild}/channels`)
    .then((response) => (response.ok ? response.json() : Promise.reject(new Error(String(response.status)))))
    .then(({ textChannels, voiceChannels, categories }) => {
      const known = new Map();
      const add = (channel) => known.set(channel.id, channel).set(channel.mention, channel);
      textChannels.forEach(add);
      for (const channel of voiceChannels) add({ ...channel, type: 'voice' });
      for (const category of categories) add({ ...category, type: 'category' });
      return { known, categories };
    })
    .catch(() => null);
  return asked;
}

function describe(option, channel) {
  const text = option.text.trim();
  option.dataset.name = channel?.name ?? text.replace(MARK, '');
  const hasNoHash = channel ? ['voice', 'category'].includes(channel.type) : !text.startsWith('#');
  option.dataset.glyph = hasNoHash ? '' : '#';
  // Gone from Discord, it was shown by its id alone.
  if (!channel && text.endsWith(option.value)) option.text = parts().dataset.unknown;
  if (channel) option.text = `${MARKS[channel.type] ?? '# '}${channel.name}`;
}

/** The categories in the order of the server, the channels out of any, the voice ones. */
function arrange(select, { known, categories }) {
  const options = offered(select);
  for (const option of options) describe(option, known.get(option.value));
  // Those of two servers are already told apart by the page.
  if (select.querySelector('optgroup')) return;
  const picked = options.filter((option) => option.selected);
  const groups = new Map(categories.map(({ id, name }) => [id, { name, options: [] }]));
  const loose = [];
  const voice = [];
  for (const option of options) {
    const channel = known.get(option.value);
    if (channel?.type === 'voice') voice.push(option);
    else (groups.get(channel?.parentId)?.options ?? loose).push(option);
  }
  const words = parts().dataset;
  const isGrouped = [...groups.values()].some((group) => group.options.length);
  const shown = [
    ...groups.values(),
    { name: isGrouped ? words.uncategorized : '', options: loose },
    { name: words.voice, options: voice },
  ].filter((group) => group.options.length);
  select.append(...shown.map((group) => {
    const element = document.createElement('optgroup');
    element.label = group.name;
    element.append(...group.options);
    return element;
  }));
  // Moving the picked option may have picked another one.
  if (picked.length) for (const option of picked) option.selected = true;
  else if (!select.multiple) select.value = '';
}

function flatten(select) {
  for (const group of select.querySelectorAll('optgroup')) group.replaceWith(...group.children);
}

function show(select, server) {
  const words = parts();
  const { dataset } = select;
  const isGroupedByPage = Boolean(select.querySelector('optgroup'));
  const empty = [...select.options].find((option) => !option.value);
  if (select.hasAttribute('data-channel-list')) {
    const isOffered = empty && !empty.disabled && !select.required;
    dataset.emptyLabel = isOffered ? empty.text.trim() : '';
    dataset.placeholder ??= empty?.text.trim() ?? '';
  } else dataset.emptyLabel = select.hasAttribute('data-clearable') ? words.dataset.none : '';
  // The button must show that nothing is picked, not the first channel.
  if (!empty && !select.multiple) {
    const isPicked = offered(select).some((option) => option.defaultSelected);
    select.prepend(new Option('', ''));
    if (!isPicked && !select.hasAttribute('data-channel-list')) select.value = '';
  }
  for (const name of ['unknown', 'notPicked', 'remove', 'add', 'search', 'noResult']) dataset[name] = words.dataset[name];
  if (!select.hasAttribute('aria-label')) {
    select.setAttribute('aria-label', dataset.placeholder || (select.multiple ? words.dataset.add : words.dataset.pick));
  }

  const box = document.createElement('div');
  box.className = `channel-select channel-select--wide${select.multiple ? ' channel-select--multiple' : ''}`;
  select.before(box);
  const icons = document.createElement('template');
  icons.content.append(words.content.cloneNode(true));
  box.append(select, icons);
  arrange(select, server);
  // The menu names its list and its lines after the id of the select.
  select.id ||= `server-channels-${unnamed += 1}`;
  const showPicked = start(select);

  // Another script may offer others.
  const changes = new MutationObserver(() => {
    if (!isGroupedByPage) flatten(select);
    arrange(select, server);
    changes.takeRecords();
    showPicked();
  });
  changes.observe(select, { childList: true });
}

const taken = new WeakSet();

/** A list of channels gets the menu of the channels, any other one `otherwise`. */
export async function asChannels(select, otherwise) {
  if (taken.has(select)) return;
  const options = offered(select);
  const mayBe = parts() && options.length > 0
    && !select.hasAttribute('data-create') && !select.hasAttribute('data-most')
    && options.every((option) => CHANNEL.test(option.value) && !option.dataset.color && !option.text.trim().startsWith('@'));
  if (!mayBe) return otherwise?.(select);
  taken.add(select);
  const server = await serverChannels();
  // A picked channel may be gone from Discord: it doesn't make the others less so.
  const isOfServer = server && options.some((option) => server.known.has(option.value))
    && (select.hasAttribute('data-channel-list') || options.every((option) => option.selected || server.known.has(option.value)));
  if (isOfServer) show(select, server);
  else otherwise?.(select);
}

const startAll = (within) => within.querySelectorAll('select[data-channel-list]').forEach((select) => asChannels(select));
startAll(document);
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
