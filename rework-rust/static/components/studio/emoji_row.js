// `components/studio/emoji_row.html`: what is drawn, its tiles as Discord will show them,
// then their emojis, made one by one: all at once, Discord refuses half of them.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { TILE, badgeSizes, badgeSvg, letterSvgs, mentionsOf, tagBadge, tileNames, usualBadge, usualLetters } from 'kotbo/studio-emoji-row-drawing';
import { readIcons, startPicker } from 'kotbo/studio-icon-picker';
import { HEAVIEST, addressOf, base64Of, download, painted, pngOf, stripOf, tilesOf, widthOf, zipOf } from 'kotbo/studio-image-files';

async function start(root) {
  const isBadge = root.dataset.emojiRow === 'badge';
  const { address, icons: iconsAddress, canUpload } = root.dataset;
  const said = JSON.parse(root.dataset.texts);
  const part = (name) => root.querySelector(`[data-${name}]`);
  const create = part('creates');
  const made = part('made');
  const state = { step: 'main', prefix: 'kotbo', look: isBadge ? usualBadge() : usualLetters() };
  let free = root.dataset.free === undefined ? null : Number(root.dataset.free);
  let icons;
  let tiles = [];
  let isBusy = false;
  let turn = 0;
  let mark = () => {};

  function showRow() {
    const label = create.querySelector('span');
    const hasRoom = free === null || tiles.length <= free;
    part('slots').textContent = part('slots').dataset.slots.replace('{count}', tiles.length).replace('{free}', free ?? '—');
    part('no-room').hidden = hasRoom;
    label.textContent = label.dataset.label.replace('{count}', tiles.length);
    create.disabled = isBusy || !tiles.length || !hasRoom || canUpload === undefined;
    create.toggleAttribute('aria-busy', isBusy);
    for (const button of root.querySelectorAll('[data-downloads]')) button.disabled = !tiles.length;
  }

  async function drawn() {
    const { look } = state;
    if (!isBadge) return Promise.all(letterSvgs(look).map((svg) => painted(addressOf(svg), TILE, TILE)));
    if (!look.text.trim() || !icons) return [];
    const label = look.uppercase ? look.text.toUpperCase() : look.text;
    const { svg, count } = badgeSvg(look, widthOf(label, { ...look, size: badgeSizes(look.heightPct).fontSize }), icons);
    return tilesOf(await painted(addressOf(svg), count * TILE, TILE), count, TILE);
  }

  /** Only the last drawing counts: they end in any order. */
  async function draw() {
    const now = ++turn;
    try {
      const next = await drawn();
      if (now !== turn) return;
      tiles = next;
      part('tiles').replaceChildren(...tiles.map((tile) => Object.assign(new Image(), { src: tile.toDataURL('image/png'), alt: '' })));
      showRow();
    } catch {
      if (now === turn) notices.error(said.unrendered);
    }
  }

  function changed() {
    showFields(root, state);
    draw();
  }

  async function createAll() {
    isBusy = true;
    made.hidden = true;
    showRow();
    const created = [];
    const row = tiles;
    const names = tileNames(state.prefix, row.length);
    try {
      for (const [at, tile] of row.entries()) {
        const blob = await pngOf(tile);
        if (blob.size > HEAVIEST) throw new Error('too heavy');
        const answer = await send('POST', address, { name: names[at], mimeType: blob.type, data: await base64Of(blob) });
        if (answer.created) created.push(answer.created);
        if (answer.slots) free = answer.slots.total - answer.slots.staticUsed;
      }
      notices.success(said.created.replace('{count}', created.length));
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : said.failed);
    }
    // Those made before a refusal are on the server.
    made.hidden = !created.length;
    made.querySelector('code').textContent = mentionsOf(created);
    isBusy = false;
    showRow();
  }

  async function downloadAs(kind) {
    if (kind === 'strip') return download(await pngOf(stripOf(tiles, TILE)), `${state.prefix || 'studio'}.png`);
    const names = tileNames(state.prefix, tiles.length);
    const files = await Promise.all(tiles.map(async (tile, at) => ({ name: `${names[at]}.png`, blob: await pngOf(tile) })));
    return download(await zipOf(files), `${state.prefix || 'studio'}.zip`);
  }

  bindFields(root, state, (path) => (path === 'step' || path === 'prefix' ? showFields(root, state) : changed()));
  root.addEventListener('studio:icon', ({ detail }) => {
    state.look.icon.name = detail;
    draw();
  });
  root.addEventListener('click', async ({ target }) => {
    const kind = target.closest('[data-downloads]')?.dataset.downloads;
    if (kind) downloadAs(kind);
    else if (target.closest('[data-creates]')) createAll();
    else if (target.closest('[data-takes-tag]')) {
      state.look = tagBadge();
      state.prefix = 'tag';
      changed();
      mark();
    } else if (target.closest('[data-copies-made]')) {
      await navigator.clipboard.writeText(made.querySelector('code').textContent);
      notices.success(said.copied);
    }
  });
  changed();
  showRow();
  if (!isBadge) return;
  try {
    icons = await readIcons(iconsAddress);
  } catch {
    return notices.error(said.unrendered);
  }
  mark = startPicker(root.querySelector('[data-icon-picker]'), icons, () => state.look.icon.name);
  draw();
}

document.querySelectorAll('[data-emoji-row]').forEach(start);
document.addEventListener('kotbo:added', ({ target }) => {
  const root = target.matches('[data-emoji-row]') ? target : target.querySelector('[data-emoji-row]');
  if (root) start(root);
});
