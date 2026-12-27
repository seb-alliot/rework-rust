// The emojis of `emojis.html`: one panel for every `[data-emoji-field]`
// of the page, filled the first time it opens. A script that fills a field
// itself sends it `kotbo:filled`.
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';
import { placeByButton } from 'kotbo/place';

const COLUMNS = 8;
const MOST_FOUND = 120;
const MOST_RECENT = 16;
// Shared with the Svelte dashboard.
const RECENT = 'kotbo:emoji-recents';
const IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

onPage('#emoji-panel', (panel, signal) => {
  const home = panel.parentElement;
  const part = (name) => panel.querySelector(`[data-part="${name}"]`);
  const section = (name) => panel.querySelector(`[data-section="${name}"]`);
  const { catalog: catalogAddress, serverEmojis: serverAddress, heaviest } = panel.dataset;
  const text = JSON.parse(panel.dataset.texts);
  const [list, search, found, note] = ['list', 'search', 'found', 'note'].map(part);

  // Part of the page instead of opened by a field.
  const isInline = panel.popover === null;

  let field;
  let button;
  let isAsked = false;
  // An emoji: its `value` in the field, its `name`, the `words` to search it by,
  // and the `image` of a server's own.
  let unicode = [];
  let ofServer = [];

  const filled = (written, values) => written.replace(/\{(\w+)\}/g, (_, name) => values[name]);
  // NFD leaves « œ » and « æ » whole. The catalogue is written the same way.
  const plain = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/œ/g, 'oe').replace(/æ/g, 'ae').trim();

  // --- What a field holds ----------------------------------------------------

  const inputOf = (holder) => holder.querySelector('input, textarea');
  const addsTo = (holder) => holder.dataset.emojiField === 'adds';

  function imageOf(value) {
    const [, moves, name, id] = value.match(/^<(a?):(\w+):(\d+)>$/) ?? [];
    return id && { image: `https://cdn.discordapp.com/emojis/${id}.${moves ? 'gif' : 'png'}?size=64`, name: `:${name}:` };
  }

  function drawn({ value, image, name }) {
    return image ? Object.assign(new Image(), { src: image, alt: name, loading: 'lazy' }) : value;
  }

  function showPicked(holder) {
    const shown = holder.querySelector('[data-shown]');
    if (!shown) return;
    const value = inputOf(holder).value.trim();
    const none = Object.assign(document.createElement('i'), { textContent: '😀' });
    shown.replaceChildren(value ? drawn({ value, ...imageOf(value) }) : none);
  }

  function write(value) {
    const input = inputOf(field);
    if (addsTo(field)) {
      const [start, end] = [input.selectionStart, input.selectionEnd];
      if (input.maxLength >= 0 && input.value.length - (end - start) + value.length > input.maxLength) return;
      input.setRangeText(value, start, end, 'end');
    } else {
      input.value = value;
      showPicked(field);
    }
    for (const type of ['input', 'change']) input.dispatchEvent(new Event(type, { bubbles: true }));
    panel.hidePopover();
  }

  // --- The lists -------------------------------------------------------------

  const readRecent = () => {
    try {
      const kept = JSON.parse(localStorage.getItem(RECENT) ?? '[]');
      return Array.isArray(kept) ? kept : [];
    } catch {
      return [];
    }
  };

  function keepRecent({ id, value, name }) {
    const kept = id ? { kind: 'custom', id, name } : { kind: 'unicode', unicode: value, label: name };
    const isSame = (other) => (id ? other.id === id : other.unicode === value);
    try {
      localStorage.setItem(RECENT, JSON.stringify([kept, ...readRecent().filter((other) => !isSame(other))].slice(0, MOST_RECENT)));
    } catch {
      // The browser keeps nothing: there is no recent emoji.
    }
  }

  const emojis = new WeakMap();

  function cell(emoji) {
    const made = Object.assign(document.createElement('button'), { type: 'button', ariaLabel: emoji.name });
    made.append(drawn({ ...emoji, name: '' }));
    emojis.set(made, emoji);
    return made;
  }

  const fill = (grid, some) => grid.replaceChildren(...some.map(cell));

  /** Those of another server, which would not show here, are left out. */
  function drawRecent() {
    const recent = readRecent().flatMap(({ id, unicode: value, label }) =>
      (id ? ofServer.find((emoji) => emoji.id === id) ?? [] : { value, name: label }));
    section('recent').hidden = !recent.length;
    panel.querySelector('[data-group="recent"]').hidden = !recent.length;
    fill(section('recent').querySelector('.emojis__grid'), recent);
  }

  function drawServer({ emojis: all, slots, canUpload }) {
    ofServer = all.filter(({ available }) => available)
      .map(({ id, name, url, mention }) => ({ id, value: mention, name, image: url, words: plain(name.replaceAll('_', ' ')) }));
    fill(section('server').querySelector('.emojis__grid'), ofServer);
    part('slots').textContent = filled(text.d1_emoji_server_slots, { used: slots.staticUsed, total: slots.total });
    part('server-note').textContent = ofServer.length ? '' : text.d1_emoji_server_empty;
    part('opens-upload').hidden = !canUpload;
    part('studio').hidden = !canUpload;
    drawRecent();
  }

  function drawCatalog(groups) {
    for (const { key, label, icon, emojis: all } of groups) {
      const some = all.map(([value, name, words]) => ({ value, name, words }));
      unicode.push(...some);
      const made = document.createElement('section');
      const title = Object.assign(document.createElement('h4'), { textContent: label });
      const grid = Object.assign(document.createElement('div'), { className: 'emojis__grid' });
      made.dataset.section = key;
      fill(grid, some);
      made.append(title, grid);
      note.before(made);
      const link = Object.assign(document.createElement('button'), { type: 'button', textContent: icon, title: label, ariaLabel: label });
      link.dataset.group = key;
      part('groups').append(link);
    }
    note.textContent = '';
  }

  async function read(address) {
    const response = await fetch(address);
    if (!response.ok) throw new Error(`${address}: ${response.status}`);
    return response.json();
  }

  function ask() {
    if (isAsked) return;
    isAsked = true;
    const again = () => { isAsked = false; };
    if (!unicode.length) {
      read(catalogAddress).then(drawCatalog).then(find).catch(() => { note.textContent = text.d1_emoji_catalog_failed; again(); });
    }
    read(serverAddress).then(drawServer).then(find).catch(() => { part('server-note').textContent = text.d1_emoji_server_unavailable; again(); });
  }

  function find() {
    const words = plain(search.value).split(/\s+/).filter(Boolean);
    const isSearched = words.length > 0;
    for (const each of panel.querySelectorAll('[data-section]')) each.hidden = isSearched;
    found.hidden = !isSearched;
    if (!isSearched) {
      drawRecent();
      if (unicode.length) note.textContent = '';
      return;
    }
    const matching = [...ofServer, ...unicode].filter((emoji) => words.every((word) => emoji.words.includes(word)));
    // The names that start with what is typed come first.
    const rank = (emoji) => (emoji.image ? 0 : plain(emoji.name).startsWith(words[0]) ? 1 : 2);
    matching.sort((a, b) => rank(a) - rank(b));
    fill(found, matching.slice(0, MOST_FOUND));
    if (unicode.length) note.textContent = matching.length ? '' : filled(text.d1_emoji_no_match, { term: search.value.trim() });
  }

  function markGroup() {
    const shown = [...panel.querySelectorAll('[data-section]:not([hidden])')];
    const current = shown.findLast(({ offsetTop }) => offsetTop <= list.scrollTop + 8) ?? shown[0];
    for (const link of part('groups').children) {
      if (link.dataset.group === current?.dataset.section) link.setAttribute('aria-current', 'true');
      else link.removeAttribute('aria-current');
    }
  }

  /** The emoji under the pointer, else the picked one. */
  function describe(emoji) {
    const picked = field && !addsTo(field) ? inputOf(field).value.trim() : '';
    const shown = emoji ?? (picked && { value: picked, ...imageOf(picked) });
    part('large').replaceChildren(...(shown ? [drawn({ ...shown, name: '' })] : []));
    part('name').textContent = emoji ? (emoji.image ? `:${emoji.name}:` : emoji.name) : picked ? text.d1_emoji_selected : text.d1_emoji_hover_hint;
    part('removes').hidden = Boolean(emoji) || !picked;
  }

  function pick(emoji) {
    keepRecent(emoji);
    if (!isInline) return write(emoji.value);
    if (found.hidden) drawRecent();
    panel.dispatchEvent(new CustomEvent('kotbo:picked', { bubbles: true, detail: emoji }));
  }

  // --- A new emoji of the server ---------------------------------------------

  // What is sent of it: its `type`, and its `data` in base64.
  let image;

  function showUpload(isOpen) {
    part('browse').hidden = isOpen;
    part('upload').hidden = !isOpen;
    if (isOpen) part('file').focus();
  }

  const readImage = (file) => new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });

  async function takeImage(file) {
    if (!file) return;
    const refusal = !IMAGES.includes(file.type) ? text.d1_emoji_upload_bad_format : file.size > heaviest ? text.too_heavy : '';
    part('refusal').textContent = refusal;
    if (refusal) return;
    // Not a `blob:` address, which the security policy refuses.
    const address = await readImage(file).catch(() => null);
    if (!address) {
      part('refusal').textContent = text.d1_emoji_upload_failed;
      return;
    }
    image = { type: file.type, data: address.split(',')[1] };
    part('image').src = address;
    part('image').hidden = false;
    part('new-name').value = nameFor(file.name.replace(/\.[^.]+$/, ''));
    part('uploads').disabled = false;
  }

  /** What Discord accepts: letters, digits and underscores. */
  const nameFor = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').replace(/\W/g, '_').replace(/_+/g, '_').replace(/^_|_$/g, '').slice(0, 32);

  async function upload() {
    part('uploads').disabled = true;
    try {
      const answer = await send('POST', serverAddress, { name: nameFor(part('new-name').value), mimeType: image.type, data: image.data });
      drawServer(answer);
      part('upload').reset();
      part('image').hidden = true;
      image = undefined;
      showUpload(false);
      const made = ofServer.find(({ id }) => id === answer.created?.id);
      if (made) pick(made);
    } catch ({ reason }) {
      part('refusal').textContent = typeof reason === 'string' ? reason : text.d1_emoji_upload_failed;
      part('uploads').disabled = false;
    }
  }

  // --- Events ----------------------------------------------------------------

  // Before the button opens the panel.
  document.addEventListener('click', ({ target }) => {
    const opener = target.closest('[popovertarget="emoji-panel"]');
    if (!opener) return;
    button = opener;
    field = opener.closest('[data-emoji-field]');
    // Outside an open dialog, nothing can be clicked.
    (opener.closest('dialog') ?? home).append(panel);
  }, { capture: true, signal });

  panel.addEventListener('beforetoggle', ({ newState }) => {
    if (newState !== 'open') return;
    search.value = '';
    showUpload(false);
    ask();
    find();
    describe();
  });
  panel.addEventListener('toggle', ({ newState }) => {
    if (newState !== 'open') {
      // The dialog may be replaced.
      if (panel.parentElement !== home) home.append(panel);
      return;
    }
    list.scrollTop = 0;
    placeByButton(panel, button);
    search.focus({ preventScroll: true });
    markGroup();
  });
  for (const type of ['scroll', 'resize']) {
    addEventListener(type, () => panel.matches(':popover-open') && placeByButton(panel, button), { passive: true, signal });
  }

  search.addEventListener('input', () => {
    list.scrollTop = 0;
    find();
  });
  search.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' && event.key !== 'ArrowDown') return;
    event.preventDefault();
    const first = [...list.querySelectorAll('.emojis__grid button')].find((each) => each.offsetParent);
    if (event.key === 'ArrowDown') first?.focus();
    else if (!found.hidden && first) pick(emojis.get(first));
  });

  const emojiAt = (target) => emojis.get(target.closest('button'));
  list.addEventListener('click', ({ target }) => {
    const emoji = emojiAt(target);
    if (emoji) pick(emoji);
  });
  for (const type of ['mouseover', 'focusin']) list.addEventListener(type, ({ target }) => describe(emojiAt(target)));
  list.addEventListener('mouseleave', () => describe());
  list.addEventListener('keydown', (event) => {
    const columns = isInline ? getComputedStyle(event.target.parentElement).gridTemplateColumns.split(' ').length : COLUMNS;
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns }[event.key];
    if (!step || !emojiAt(event.target)) return;
    event.preventDefault();
    const all = [...list.querySelectorAll('.emojis__grid button')].filter((each) => each.offsetParent);
    const at = all.indexOf(event.target) + step;
    if (at < 0) search.focus();
    else all[Math.min(at, all.length - 1)].focus();
  });
  list.addEventListener('scroll', markGroup, { passive: true });
  part('groups').addEventListener('click', ({ target }) => {
    const group = target.closest('[data-group]')?.dataset.group;
    if (!group) return;
    if (search.value) {
      search.value = '';
      find();
    }
    list.scrollTop = section(group).offsetTop;
    markGroup();
  });
  part('removes').addEventListener('click', () => write(''));

  part('opens-upload').addEventListener('click', () => showUpload(true));
  part('closes-upload').addEventListener('click', () => showUpload(false));
  part('file').addEventListener('change', ({ target }) => takeImage(target.files[0]));
  part('new-name').addEventListener('change', ({ target }) => { target.value = nameFor(target.value); });
  for (const type of ['dragover', 'dragleave', 'drop']) {
    part('drop').addEventListener(type, (event) => {
      event.preventDefault();
      event.currentTarget.toggleAttribute('data-over', type === 'dragover');
      if (type === 'drop') takeImage(event.dataTransfer.files[0]);
    });
  }
  part('upload').addEventListener('submit', (event) => {
    event.preventDefault();
    upload();
  });

  const showAll = (within) => within.querySelectorAll('[data-emoji-field]').forEach(showPicked);
  for (const type of ['kotbo:filled', 'kotbo:replaced']) document.addEventListener(type, ({ target }) => showAll(target), { signal });
  showAll(document);
  if (isInline) {
    ask();
    describe();
  }
});
