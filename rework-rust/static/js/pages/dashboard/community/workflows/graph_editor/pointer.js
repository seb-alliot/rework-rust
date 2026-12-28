// The pointer and the keys: cards moved, wires drawn, the view dragged.
import { resolveNodeInputs, resolveNodeOutputs } from '../../../../../shared/workflow/catalog.js';
import { wirePath } from './wires.js';

export function followPointer(editor) {
  let gesture = null;

  editor.canvas.addEventListener('pointerdown', (event) => {
    if (event.button !== 0 || event.target.closest('.wf-canvas__controls')) return;
    const dot = event.target.closest('.wf-handle');
    const card = event.target.closest('.wf-node');
    const wire = event.target.closest('.wf-wire');
    if (dot && !editor.readonly) {
      event.preventDefault();
      const from = { nodeId: dot.dataset.node, handleId: dot.dataset.handle, kind: dot.dataset.kind };
      const start = editor.portPoint(from.nodeId, from.handleId, from.kind);
      const line = editor.svg('path', { class: 'wf-wire__draft' });
      editor.wires.append(line);
      gesture = { type: 'wire', from, start, line };
    } else if (card && !event.target.closest('.nodrag, input, select, textarea, button, label')) {
      const node = editor.nodes.find((each) => each.id === card.dataset.node);
      gesture = { type: 'card', node, card, x: event.clientX, y: event.clientY, origin: { ...node.position }, moved: false };
    } else if (wire) {
      selectEdge(wire.dataset.edge);
      return;
    } else if (!card) {
      gesture = { type: 'pan', x: event.clientX, y: event.clientY, origin: { x: editor.view.x, y: editor.view.y }, moved: false };
    } else {
      return;
    }
    editor.canvas.setPointerCapture(event.pointerId);
  });

  editor.canvas.addEventListener('pointermove', (event) => {
    if (!gesture) return;
    if (gesture.type === 'pan') {
      const dx = event.clientX - gesture.x;
      const dy = event.clientY - gesture.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) gesture.moved = true;
      editor.view = { ...editor.view, x: gesture.origin.x + dx, y: gesture.origin.y + dy };
      editor.applyView();
    } else if (gesture.type === 'card') {
      const dx = (event.clientX - gesture.x) / editor.view.zoom;
      const dy = (event.clientY - gesture.y) / editor.view.zoom;
      if (Math.abs(dx) + Math.abs(dy) > 3) gesture.moved = true;
      if (!gesture.moved || editor.readonly) return;
      gesture.node.position = { x: gesture.origin.x + dx, y: gesture.origin.y + dy };
      gesture.card.style.transform = `translate(${gesture.node.position.x}px, ${gesture.node.position.y}px)`;
      editor.drawEdges();
    } else if (gesture.type === 'wire' && gesture.start) {
      const point = editor.toFlow(event.clientX, event.clientY);
      const outward = gesture.from.kind === 'source';
      gesture.line.setAttribute('d', outward ? wirePath(gesture.start, point) : wirePath(point, gesture.start));
    }
  });

  editor.canvas.addEventListener('pointerup', (event) => {
    const done = gesture;
    gesture = null;
    if (!done) return;
    if (done.type === 'pan' && !done.moved) {
      editor.selectedId = null;
      editor.selectedEdgeId = null;
      editor.onSelectNode?.(null);
      editor.draw();
    } else if (done.type === 'card') {
      if (done.moved && !editor.readonly) {
        editor.revalidate();
      } else {
        editor.selectedId = done.node.id;
        editor.selectedEdgeId = null;
        editor.onSelectNode?.(done.node.id);
        editor.draw();
      }
    } else if (done.type === 'wire') {
      done.line.remove();
      const over = document.elementFromPoint(event.clientX, event.clientY)?.closest('.wf-handle');
      const { from } = done;
      if (over && over.dataset.kind !== from.kind) {
        const link = from.kind === 'source'
          ? { source: from.nodeId, sourceHandle: from.handleId, target: over.dataset.node, targetHandle: over.dataset.handle }
          : { source: over.dataset.node, sourceHandle: over.dataset.handle, target: from.nodeId, targetHandle: from.handleId };
        if (editor.isValidConnection(link)) editor.connect(link);
      } else if (!over) {
        // A wire let go in the void offers the block that would take it.
        const current = editor.toGraph();
        const node = current.nodes.find((each) => each.id === from.nodeId);
        const ports = node ? (from.kind === 'source' ? resolveNodeOutputs(node, current) : resolveNodeInputs(node)) : [];
        const port = ports.find((each) => each.id === from.handleId);
        if (port) editor.connectPicker({ ...from, portType: port.type });
      }
    }
  });

  editor.canvas.addEventListener('wheel', (event) => {
    // Over the menu of a card, the wheel scrolls its list.
    if (event.target.closest('.channel-select')) return;
    event.preventDefault();
    editor.zoomBy(event.deltaY < 0 ? 1.1 : 1 / 1.1, event.clientX, event.clientY);
  }, { passive: false });

  editor.canvas.addEventListener('dragover', (event) => {
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
  });

  editor.canvas.addEventListener('drop', (event) => {
    event.preventDefault();
    const type = event.dataTransfer?.getData('application/kotbo-node-type');
    if (!type) return;
    // Where it is dropped, the canvas moved or zoomed included.
    const point = editor.toFlow(event.clientX, event.clientY);
    editor.addNodeAt(type, { x: point.x - 80, y: point.y - 40 });
  });

  function selectEdge(id) {
    editor.selectedEdgeId = id;
    editor.selectedId = null;
    editor.onSelectNode?.(null);
    editor.draw();
  }

  function onKey(event) {
    if (editor.readonly || !editor.host.isConnected) return;
    if (event.target.closest?.('input, textarea, select, [contenteditable="true"], dialog')) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
      event.preventDefault();
      editor.undo();
      return;
    }
    if (event.key === 'Delete' || event.key === 'Backspace') {
      if (editor.selectedEdgeId) editor.deleteSelectedEdge();
      else if (editor.selectedId) editor.deleteSelected();
    }
  }
  addEventListener('keydown', onKey);

  Object.assign(editor, { onKey });
}
