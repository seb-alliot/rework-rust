// The section one is in, and the handle that moves a block.
import {
  blockAt,
  deleteBlock,
  duplicateBlock,
  moveBlock,
  sectionAt,
  startNodeDrag,
} from '../section_commands.js';

export function addBlockHandle(site) {
  // ─── Sections and the handle of the blocks ─────────────────────────────────

  function trackActiveSection(changed) {
    const section = sectionAt(changed.state.doc, changed.state.selection.from);
    const next = section ? { pos: section.pos, index: section.index, attrs: { ...section.node.attrs } } : null;
    if (JSON.stringify(next) !== JSON.stringify(site.activeSection)) {
      site.activeSection = next;
      site.given.onActiveSection?.(site.activeSection);
    }
  }

  /** The handle of the block holding `pos`, in the left margin of the block. */
  function locateBlock(pos) {
    if (!site.editor) return null;
    const block = blockAt(site.editor.state.doc, pos);
    if (!block) return null;
    const dom = site.editor.view.nodeDOM(block.pos);
    if (!(dom instanceof HTMLElement)) return null;
    const rect = dom.getBoundingClientRect();
    const base = site.wrap.getBoundingClientRect();
    return { pos: block.pos, top: rect.top - base.top, left: Math.max(0, rect.left - base.left - 30) };
  }

  function drawHandle() {
    const isShown = Boolean(site.blockHandle && site.editor && !site.readOnly);
    site.handle.hidden = !isShown;
    if (!isShown) site.blockMenuOpen = false;
    else {
      site.handle.style.setProperty('top', `${site.blockHandle.top}px`);
      site.handle.style.setProperty('left', `${site.blockHandle.left}px`);
    }
    site.grip.setAttribute('aria-expanded', String(site.blockMenuOpen));
    site.blockMenu.hidden = !site.blockMenuOpen;
  }

  site.wrap.addEventListener('mousemove', (event) => {
    if (!site.editor || site.blockMenuOpen || site.readOnly) return;
    const found = site.editor.view.posAtCoords({ left: event.clientX, top: event.clientY });
    if (!found) return;
    const next = locateBlock(found.inside >= 0 ? found.inside : found.pos);
    if (next) {
      site.blockHandle = next;
      drawHandle();
    }
  });

  function blockAction(run) {
    if (!site.editor || !site.blockHandle) return;
    run(site.editor, site.blockHandle.pos);
    site.blockMenuOpen = false;
    drawHandle();
    site.editor.commands.focus();
  }

  const BLOCK_ACTIONS = {
    up: (shown, pos) => moveBlock(shown, pos, 'up'),
    down: (shown, pos) => moveBlock(shown, pos, 'down'),
    left: (shown, pos) => moveBlock(shown, pos, 'left'),
    right: (shown, pos) => moveBlock(shown, pos, 'right'),
    duplicate: duplicateBlock,
    delete: deleteBlock,
  };
  site.grip.addEventListener('dragstart', (event) => site.editor && site.blockHandle && startNodeDrag(site.editor, site.blockHandle.pos, event));
  site.grip.addEventListener('click', () => {
    site.blockMenuOpen = !site.blockMenuOpen;
    drawHandle();
  });
  site.blockMenu.addEventListener('click', ({ target }) => {
    const action = target.closest('[data-block-action]')?.dataset.blockAction;
    if (action) blockAction(BLOCK_ACTIONS[action]);
  });

  Object.assign(site, { trackActiveSection, locateBlock, drawHandle });
}
