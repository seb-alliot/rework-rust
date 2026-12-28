// The blocks moved and stretched with the pointer, while the page is laid out.
import { spanOf } from './board.js';

/** What a handle is dragged for one more column, or one more row. */
const DRAGGED = { colSpan: 280, rowSpan: 200 };

function followDrags(board) {
  const { grid } = board;
  let dragged;
  const markTarget = (target) => {
    for (const block of board.blocks()) block.classList.toggle('home-block--target', block === target);
  };
  grid.addEventListener('dragstart', (event) => {
    const block = event.target.closest?.('[data-block]');
    if (!board.isEditing() || !block) return;
    dragged = block;
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', block.dataset.block);
    requestAnimationFrame(() => block.classList.add('home-block--dragged'));
  });
  grid.addEventListener('dragover', (event) => {
    if (!dragged) return;
    event.preventDefault();
    const over = event.target.closest('[data-block]');
    markTarget(over === dragged ? null : over);
  });
  grid.addEventListener('dragleave', (event) => {
    if (!grid.contains(event.relatedTarget)) markTarget(null);
  });
  grid.addEventListener('drop', (event) => {
    if (!dragged) return;
    event.preventDefault();
    const over = event.target.closest('[data-block]');
    if (over && over !== dragged) board.drop(dragged.dataset.block, over.dataset.block);
  });
  grid.addEventListener('dragend', () => {
    dragged?.classList.remove('home-block--dragged');
    dragged = undefined;
    markTarget(null);
  });
}

function followHandles({ grid, arrange, drawOrSay, itemOf, resize }) {
  grid.addEventListener('pointerdown', (event) => {
    const handle = event.target.closest('[data-stretches]');
    if (!handle) return;
    // Not the start of a drag of the block.
    event.preventDefault();
    const side = handle.dataset.stretches;
    const block = handle.closest('[data-block]');
    const id = block.dataset.block;
    const from = side === 'colSpan' ? event.clientX : event.clientY;
    const span = itemOf(id)[side];
    block.draggable = false;
    handle.setPointerCapture(event.pointerId);
    const stretch = (moved) => {
      const by = (side === 'colSpan' ? moved.clientX : moved.clientY) - from;
      const next = spanOf(Math.max(1, span + Math.round(by / DRAGGED[side])));
      if (next !== itemOf(id)[side]) resize(id, side, next);
    };
    const release = () => {
      handle.removeEventListener('pointermove', stretch);
      arrange();
      if (itemOf(id)[side] !== span) drawOrSay();
    };
    handle.addEventListener('pointermove', stretch);
    handle.addEventListener('lostpointercapture', release, { once: true });
  });
}

export function followPointer(board) {
  followDrags(board);
  followHandles(board);
}
