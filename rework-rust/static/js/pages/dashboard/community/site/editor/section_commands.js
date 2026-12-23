// What the editor does to sections and blocks: find, move, copy, delete, set.
// The document is always doc > section+ > column+ > block+, and each of these
// keeps it so (`sectionCommands.ts` of the Svelte dashboard, types removed).
import { Fragment } from 'kotbo/rich-editor';
import { NodeSelection } from 'kotbo/rich-editor';
import { SITE_SECTION_DEFAULTS } from 'kotbo/site';
export function sectionAt(doc, pos) {
  const $pos = doc.resolve(Math.max(0, Math.min(pos, doc.content.size)));
  if ($pos.depth === 0) {
    const node = $pos.nodeAfter;
    return node?.type.name === 'section' ? { pos, index: $pos.index(0), node } : null;
  }
  const node = $pos.node(1);
  return node.type.name === 'section' ? { pos: $pos.before(1), index: $pos.index(0), node } : null;
}
export function blockAt(doc, pos) {
  const $pos = doc.resolve(Math.max(0, Math.min(pos, doc.content.size)));
  let blockPos;
  let node;
  if ($pos.depth >= 3) {
    blockPos = $pos.before(3);
    node = $pos.node(3);
  }
  else if ($pos.depth === 2) {
    blockPos = pos;
    node = $pos.nodeAfter;
  }
  else {
    return null;
  }
  if (!node)
    return null;
  const $block = doc.resolve(blockPos);
  if ($block.parent.type.name !== 'column')
    return null;
  const section = sectionAt(doc, blockPos);
  if (!section)
    return null;
  return { pos: blockPos, node, section, columnIndex: $block.index(1), columnPos: $block.before(2), index: $block.index(2) };
}
function columnStart(section, columnIndex) {
  let pos = section.pos + 1;
  for (let i = 0; i < columnIndex; i += 1)
    pos += section.node.child(i).nodeSize;
  return pos;
}
function removeAt(state, tr, from) {
  const node = tr.doc.nodeAt(from);
  if (!node)
    return;
  const $from = tr.doc.resolve(from);
  if ($from.parent.childCount > 1) {
    tr.delete(from, from + node.nodeSize);
  }
  else if (node.type.name === 'section') {
    tr.replaceWith(from, from + node.nodeSize, emptySection(state));
  }
  else {
    tr.replaceWith(from, from + node.nodeSize, state.schema.nodes.paragraph.create());
  }
}
function emptySection(state, attrs = {}) {
  return state.schema.nodes.section.create({ ...SITE_SECTION_DEFAULTS, ...attrs }, state.schema.nodes.column.createAndFill());
}
function moveNode(editor, from, to) {
  return editor
    .chain()
    .command(({ tr, state }) => {
    const node = tr.doc.nodeAt(from);
    if (!node)
      return false;
    removeAt(state, tr, from);
    const target = tr.mapping.map(to);
    tr.insert(target, node);
    tr.setSelection(NodeSelection.create(tr.doc, target));
    return true;
  })
    .run();
}
export function moveSection(editor, pos, direction) {
  const doc = editor.state.doc;
  const section = sectionAt(doc, pos);
  if (!section)
    return false;
  const targetIndex = section.index + direction;
  if (targetIndex < 0 || targetIndex >= doc.childCount)
    return false;
  const neighbour = doc.child(targetIndex);
  const to = direction < 0 ? section.pos - neighbour.nodeSize : section.pos + section.node.nodeSize + neighbour.nodeSize;
  return moveNode(editor, section.pos, to);
}
export function duplicateSection(editor, pos) {
  const section = sectionAt(editor.state.doc, pos);
  if (!section)
    return false;
  const at = section.pos + section.node.nodeSize;
  const copy = section.node.type.create({ ...section.node.attrs, anchor: '' }, section.node.content);
  return editor.chain().command(({ tr }) => {
    tr.insert(at, copy);
    tr.setSelection(NodeSelection.create(tr.doc, at));
    return true;
  }).run();
}
export function deleteSection(editor, pos) {
  const section = sectionAt(editor.state.doc, pos);
  if (!section)
    return false;
  return editor.chain().command(({ tr, state }) => {
    removeAt(state, tr, section.pos);
    return true;
  }).run();
}
export function setSectionAttrs(editor, pos, attrs) {
  const section = sectionAt(editor.state.doc, pos);
  if (!section)
    return false;
  return editor.chain().command(({ tr }) => {
    tr.setNodeMarkup(section.pos, undefined, { ...section.node.attrs, ...attrs });
    return true;
  }).run();
}
export function setSectionLayout(editor, pos, layout) {
  const section = sectionAt(editor.state.doc, pos);
  if (!section)
    return false;
  const wanted = layout.split('-').length;
  return editor.chain().command(({ tr, state }) => {
    const { column } = state.schema.nodes;
    const columns = [];
    section.node.forEach((child) => columns.push(child));
    let next;
    if (wanted < columns.length) {
      const merged = [];
      for (const col of columns.slice(wanted - 1))
        col.forEach((block) => merged.push(block));
      next = [...columns.slice(0, wanted - 1), column.create(null, Fragment.fromArray(merged))];
    }
    else {
      next = [...columns];
      while (next.length < wanted)
        next.push(column.createAndFill());
    }
    tr.replaceWith(section.pos, section.pos + section.node.nodeSize, section.node.type.create({ ...section.node.attrs, layout }, Fragment.fromArray(next)));
    return true;
  }).run();
}
export function insertSection(editor, json, afterPos) {
  const doc = editor.state.doc;
  const section = afterPos === null ? null : sectionAt(doc, afterPos);
  const at = section ? section.pos + section.node.nodeSize : doc.content.size;
  return editor.chain().command(({ tr, state }) => {
    const node = state.schema.nodeFromJSON(json);
    tr.insert(at, node);
    tr.setSelection(NodeSelection.create(tr.doc, at));
    tr.scrollIntoView();
    return true;
  }).run();
}
export function moveBlock(editor, pos, move) {
  const doc = editor.state.doc;
  const block = blockAt(doc, pos);
  if (!block)
    return false;
  const column = doc.nodeAt(block.columnPos);
  if (move === 'up' || move === 'down') {
    const delta = move === 'up' ? -1 : 1;
    const siblingIndex = block.index + delta;
    if (siblingIndex >= 0 && siblingIndex < column.childCount) {
      const sibling = column.child(siblingIndex);
      const to = delta < 0 ? block.pos - sibling.nodeSize : block.pos + block.node.nodeSize + sibling.nodeSize;
      return moveNode(editor, block.pos, to);
    }
    const neighbourIndex = block.section.index + delta;
    if (neighbourIndex < 0 || neighbourIndex >= doc.childCount)
      return false;
    let neighbourPos = 0;
    for (let i = 0; i < neighbourIndex; i += 1)
      neighbourPos += doc.child(i).nodeSize;
    const neighbour = { pos: neighbourPos, index: neighbourIndex, node: doc.child(neighbourIndex) };
    const colIndex = Math.min(block.columnIndex, neighbour.node.childCount - 1);
    const start = columnStart(neighbour, colIndex);
    const target = neighbour.node.child(colIndex);
    return moveNode(editor, block.pos, delta < 0 ? start + target.nodeSize - 1 : start + 1);
  }
  const colIndex = block.columnIndex + (move === 'left' ? -1 : 1);
  if (colIndex < 0 || colIndex >= block.section.node.childCount)
    return false;
  const start = columnStart(block.section, colIndex);
  return moveNode(editor, block.pos, start + block.section.node.child(colIndex).nodeSize - 1);
}
export function duplicateBlock(editor, pos) {
  const block = blockAt(editor.state.doc, pos);
  if (!block)
    return false;
  const at = block.pos + block.node.nodeSize;
  return editor.chain().command(({ tr }) => {
    tr.insert(at, block.node.copy(block.node.content));
    tr.setSelection(NodeSelection.create(tr.doc, at));
    return true;
  }).run();
}
export function deleteBlock(editor, pos) {
  const block = blockAt(editor.state.doc, pos);
  if (!block)
    return false;
  return editor.chain().command(({ tr, state }) => {
    removeAt(state, tr, block.pos);
    return true;
  }).run();
}
export function startNodeDrag(editor, pos, event) {
  const view = editor.view;
  const selection = NodeSelection.create(view.state.doc, pos);
  view.dispatch(view.state.tr.setSelection(selection));
  const slice = selection.content();
  const { dom, text } = view.serializeForClipboard(slice);
  if (event.dataTransfer) {
    event.dataTransfer.clearData();
    event.dataTransfer.setData('text/html', dom.innerHTML);
    event.dataTransfer.setData('text/plain', text);
    event.dataTransfer.effectAllowed = 'copyMove';
    const image = view.nodeDOM(pos);
    if (image instanceof HTMLElement)
      event.dataTransfer.setDragImage(image, 0, 0);
  }
  view.dragging = { slice, move: true };
}
