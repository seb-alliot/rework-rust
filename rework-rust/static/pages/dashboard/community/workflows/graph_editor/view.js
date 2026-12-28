// The view of the canvas: moved, zoomed, and fitted to its cards.

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 2;

export function addView(editor) {
  function applyView() {
    editor.layer.style.transform = `translate(${editor.view.x}px, ${editor.view.y}px) scale(${editor.view.zoom})`;
    editor.canvas.style.setProperty('--grid-size', `${18 * editor.view.zoom}px`);
    editor.canvas.style.setProperty('--grid-x', `${editor.view.x}px`);
    editor.canvas.style.setProperty('--grid-y', `${editor.view.y}px`);
  }

  /** A point of the screen, in the graph's coordinates. */
  function toFlow(clientX, clientY) {
    const box = editor.canvas.getBoundingClientRect();
    return { x: (clientX - box.left - editor.view.x) / editor.view.zoom, y: (clientY - box.top - editor.view.y) / editor.view.zoom };
  }

  function zoomBy(factor, clientX, clientY) {
    const box = editor.canvas.getBoundingClientRect();
    const px = clientX ?? box.left + box.width / 2;
    const py = clientY ?? box.top + box.height / 2;
    const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, editor.view.zoom * factor));
    const ratio = zoom / editor.view.zoom;
    editor.view = { zoom, x: px - box.left - (px - box.left - editor.view.x) * ratio, y: py - box.top - (py - box.top - editor.view.y) * ratio };
    applyView();
  }

  /** The whole graph in sight, or a single card (`only`) at most at 100 %. */
  function fitView(only = null) {
    const box = editor.canvas.getBoundingClientRect();
    const shown = [...editor.cards.children].filter((card) => !only || card.dataset.node === only);
    if (shown.length === 0 || box.width === 0) {
      editor.view = { x: 0, y: 0, zoom: 1 };
      applyView();
      return;
    }
    let left = Infinity; let top = Infinity; let right = -Infinity; let bottom = -Infinity;
    for (const card of shown) {
      const node = editor.nodes.find((each) => each.id === card.dataset.node);
      if (!node) continue;
      left = Math.min(left, node.position.x);
      top = Math.min(top, node.position.y);
      right = Math.max(right, node.position.x + card.offsetWidth);
      bottom = Math.max(bottom, node.position.y + card.offsetHeight);
    }
    const padding = 0.1;
    const width = (right - left) * (1 + padding * 2);
    const height = (bottom - top) * (1 + padding * 2);
    const zoom = Math.min(only ? 1 : MAX_ZOOM, Math.max(MIN_ZOOM, Math.min(box.width / width, box.height / height)));
    editor.view = {
      zoom,
      x: box.width / 2 - ((left + right) / 2) * zoom,
      y: box.height / 2 - ((top + bottom) / 2) * zoom,
    };
    applyView();
    editor.drawEdges();
  }

  Object.assign(editor, { applyView, toFlow, zoomBy, fitView });
}
