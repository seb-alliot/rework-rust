// The blocks of the home page, laid out as `layout` says. The server draws them,
// `?layout=channels-1-2` answering some of them alone: what a block lists depends on its
// size. Those that take time to read (`data-awaited`) are asked for once the page is there.
import { writeDates } from 'kotbo/dates';
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { applyComputedStyles } from 'kotbo/styles';
import { fillNotes, tick } from './block_contents.js';

const LARGEST_SPAN = 3;
export const spanOf = (span) => Math.min(LARGEST_SPAN, Math.max(1, Math.trunc(span) || 1));

/** The next width or height of a block, back to the least after the largest. */
export const nextSpan = (span) => (span % LARGEST_SPAN) + 1;

const isPhone = matchMedia('(max-width: 767px)');
const isAwaited = (block) => block.dataset.awaited !== undefined;

const isDrawnAs = (block, { colSpan, rowSpan }) => block && !isAwaited(block) && block.dataset.resized === undefined
  && block.dataset.cols === String(colSpan) && block.dataset.rows === String(rowSpan);

/** A block as it was before it was equipped. */
function bare(block) {
  const copy = block.cloneNode(true);
  for (const tool of copy.querySelectorAll('[data-block-tools]')) tool.remove();
  return copy;
}

export function boardOf(home, signal) {
  const grid = home.querySelector('[data-blocks]');
  const usualLayout = JSON.parse(home.dataset.usual);

  let layout = JSON.parse(home.dataset.layout);
  /** What « Annuler » goes back to: the layout, and its blocks. */
  let before;

  const blocks = () => [...grid.querySelectorAll('[data-block]')];
  const blockOf = (id) => blocks().find((block) => block.dataset.block === id);
  const itemOf = (id) => layout.find((item) => item.id === id);
  const visible = () => layout.filter((item) => item.visible);

  /** Every block has its place in it, those it doesn't name hidden at the end. */
  function completed(items) {
    const known = new Map(usualLayout.map((item) => [item.id, item]));
    const kept = [];
    for (const { id, colSpan, rowSpan, visible: isShown } of items) {
      if (known.delete(id)) kept.push({ id, colSpan: spanOf(colSpan), rowSpan: spanOf(rowSpan), visible: Boolean(isShown) });
    }
    return [...kept, ...[...known.values()].map((item) => ({ ...item, colSpan: 1, rowSpan: 1, visible: false }))];
  }

  let latest = 0;
  /** Puts the blocks of the layout in their order, and asks for those that miss or
      that changed size. */
  async function draw() {
    const turn = ++latest;
    arrange();
    const missing = visible().filter((item) => !isDrawnAs(blockOf(item.id), item));
    if (!missing.length) return;
    const asked = missing.map(({ id, colSpan, rowSpan }) => `${id}-${colSpan}-${rowSpan}`).join(',');
    const address = new URL(location.href);
    address.searchParams.set('layout', asked);
    address.searchParams.delete('importPreset');
    address.searchParams.delete('all');
    const drawn = await read(address, { as: 'part' });
    // Another change was made meanwhile: it asks for what it needs itself.
    if (turn !== latest || signal.aborted) return;
    for (const block of [...drawn.querySelectorAll('[data-block]')]) {
      applyComputedStyles(block);
      writeDates(block);
      const old = blockOf(block.dataset.block);
      if (old) old.replaceWith(block);
      else grid.append(block);
      block.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    }
    fillNotes(grid);
    tick(grid);
    arrange();
  }

  /** The blocks still awaited say that nothing came. */
  function giveUp() {
    for (const block of blocks().filter(isAwaited)) {
      block.removeAttribute('aria-busy');
      for (const part of block.querySelectorAll('[data-while-awaited]')) part.hidden = true;
      for (const part of block.querySelectorAll('[data-if-unread]')) part.hidden = false;
    }
  }

  const drawOrSay = () => draw().catch(() => {
    if (signal.aborted) return;
    giveUp();
    notices.error(document.body.dataset.saveFailed);
  });

  function arrange() {
    const shown = visible();
    for (const block of blocks()) if (!shown.some((item) => item.id === block.dataset.block)) block.remove();
    // Moved only when they must be: what is focused stays so.
    shown.map((item) => blockOf(item.id)).filter(Boolean).forEach((block, at) => {
      if (grid.children[at] !== block) grid.insertBefore(block, grid.children[at] ?? null);
    });
    home.querySelector('[data-no-block]').hidden = shown.length > 0 || Boolean(before);
    if (before) blocks().forEach(equip);
    for (const choice of document.querySelectorAll('[data-module]')) {
      const isShown = shown.some((item) => item.id === choice.dataset.module);
      choice.querySelector('[data-is-shown]').hidden = !isShown;
      choice.querySelector('[data-adds]').hidden = isShown;
    }
  }

  /** The buttons and the handles of a block. */
  function equip(block, at, all) {
    if (!block.querySelector('[data-block-tools]')) {
      block.append(home.querySelector('template[data-tools]').content.cloneNode(true));
      block.querySelector('.home-block__body').inert = true;
    }
    block.draggable = !isPhone.matches;
    block.querySelector('[data-moves="-1"]').disabled = at === 0;
    block.querySelector('[data-moves="1"]').disabled = at === all.length - 1;
    const item = itemOf(block.dataset.block);
    for (const button of block.querySelectorAll('[data-widens]')) {
      const span = item[button.dataset.widens];
      const said = button.dataset.label.replace('{n}', span);
      button.textContent = `${span}${button.dataset.widens === 'colSpan' ? 'c' : 'r'}`;
      button.title = said;
      button.setAttribute('aria-label', said);
    }
  }

  function showEditing(isEditing) {
    home.classList.toggle('home--editing', isEditing);
    for (const part of home.querySelectorAll('[data-while-editing]')) part.hidden = !isEditing;
    for (const part of home.querySelectorAll('[data-while-reading]')) part.hidden = isEditing;
  }

  /** What is shown now is what « Annuler » comes back to. */
  function remember() {
    before = { layout: structuredClone(layout), blocks: blocks().map(bare) };
  }

  function stop() {
    before = undefined;
    for (const tool of grid.querySelectorAll('[data-block-tools]')) tool.remove();
    for (const block of blocks()) {
      block.draggable = false;
      block.querySelector('.home-block__body').inert = false;
    }
    showEditing(false);
    arrange();
  }

  function resize(id, side, span) {
    itemOf(id)[side] = span;
    const block = blockOf(id);
    block.dataset[side === 'colSpan' ? 'cols' : 'rows'] = span;
    // Shown at its new size at once, its content follows.
    block.dataset.resized = '';
    arrange();
  }

  return {
    grid,
    blocks,
    itemOf,
    visible,
    arrange,
    drawOrSay,
    remember,
    resize,
    stop,
    isEditing: () => Boolean(before),
    whole: () => layout,

    /** Those the page opened without. Nothing was asked: nothing is said if it fails. */
    bringAwaited: () => (blocks().some(isAwaited) ? draw().catch(giveUp) : undefined),

    start() {
      remember();
      showEditing(true);
      arrange();
    },

    cancel() {
      latest += 1;
      layout = before.layout;
      grid.replaceChildren(...before.blocks);
      // Copies: htmx doesn't know them yet.
      for (const block of before.blocks) window.htmx.process(block);
      fillNotes(grid);
      stop();
      // Those that were still awaited then.
      drawOrSay();
    },

    /** Shows a layout without saving it: the usual one without `items`. */
    lay(items) {
      layout = items ? completed(items) : structuredClone(usualLayout);
      return drawOrSay();
    },

    add(id) {
      itemOf(id).visible = true;
      drawOrSay();
    },

    hide(id) {
      itemOf(id).visible = false;
      arrange();
    },

    /** With the block before or after it on screen: hidden ones may be between. */
    move(id, step) {
      const shown = visible();
      const next = shown[shown.findIndex((item) => item.id === id) + step];
      if (!next) return;
      const [from, to] = [layout.indexOf(itemOf(id)), layout.indexOf(next)];
      [layout[from], layout[to]] = [layout[to], layout[from]];
      arrange();
    },

    /** In the place of the block `over`, which follows. */
    drop(id, over) {
      const [from, to] = [id, over].map((each) => layout.indexOf(itemOf(each)));
      layout.splice(to, 0, ...layout.splice(from, 1));
      arrange();
    },
  };
}
