// `components/studio/emoji_row.html`: what is drawn, its tiles as Discord will show them,
// then their emojis, which the server has the bot make.
import { notices } from 'kotbo/notices';
import { onPart } from 'kotbo/page';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { TILE, badgeSizes, badgeSvg, letterSvgs, tagBadge, tileNames, usualBadge, usualLetters } from 'kotbo/studio-emoji-row-drawing';
import { readIcons, startPicker } from 'kotbo/studio-icon-picker';
import { HEAVIEST, addressOf, base64Of, download, painted, pngOf, sendDrawn, stripOf, tilesOf, widthOf, zipOf } from 'kotbo/studio-image-files';

async function start(root) {
  const isBadge = root.dataset.emojiRow === 'badge';
  const { icons: iconsAddress, canUpload } = root.dataset;
  const said = JSON.parse(root.dataset.texts);
  const part = (name) => root.querySelector(`[data-${name}]`);
  const create = part('creates');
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
    part('made').hidden = true;
    showRow();
    const names = tileNames(state.prefix, tiles.length);
    try {
      const images = await Promise.all(tiles.map(pngOf));
      if (images.some(({ size }) => size > HEAVIEST)) throw new Error('too heavy');
      const data = await Promise.all(images.map(base64Of));
      // Those made before a refusal are on the server: the part `made` comes back with them.
      await sendDrawn(root, 'drawn_emojis', { name: names, mimeType: 'image/png', data });
      const { free: left } = part('made').dataset;
      if (left !== undefined) free = Number(left);
    } catch {
      notices.error(said.failed);
    }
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
      await navigator.clipboard.writeText(part('made').querySelector('code').textContent);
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

onPart('[data-emoji-row]', start);
