// The wires between the ports of the cards, an SVG under them.
import { resolveNodeOutputs } from '../../../../../shared/workflow/catalog.js';
import { ANIMATED_EDGE_NODE_LIMIT } from './block_choices.js';

/** A bezier from an output (right) to an input (left), as the library drew it. */
export function wirePath(from, to) {
  const reach = Math.max(Math.abs(to.x - from.x) * 0.5, 40);
  return `M ${from.x},${from.y} C ${from.x + reach},${from.y} ${to.x - reach},${to.y} ${to.x},${to.y}`;
}

export function addWires(editor) {
  let isWiringAsked = false;
  /** The menus of channels change the height of the cards: the wires follow, once. */
  function drawEdgesSoon() {
    if (isWiringAsked) return;
    isWiringAsked = true;
    requestAnimationFrame(() => {
      isWiringAsked = false;
      if (editor.host.isConnected) drawEdges();
    });
  }

  function portPoint(nodeId, handleId, kind) {
    const dot = editor.cards.querySelector(`.wf-handle[data-node="${CSS.escape(nodeId)}"][data-handle="${CSS.escape(handleId)}"][data-kind="${kind}"]`);
    if (!dot) return null;
    const box = dot.getBoundingClientRect();
    return editor.toFlow(box.left + box.width / 2, box.top + box.height / 2);
  }

  function isExecEdge(current, edge) {
    const source = current.nodes.find((node) => node.id === edge.source);
    if (!source) return false;
    return resolveNodeOutputs(source, current).find((port) => port.id === edge.sourceHandle)?.type === 'Exec';
  }

  function svg(tag, attributes) {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
    return node;
  }

  function drawEdges() {
    const current = editor.toGraph();
    const animate = current.nodes.length <= ANIMATED_EDGE_NODE_LIMIT;
    editor.wires.replaceChildren();
    for (const edge of editor.edges) {
      const from = portPoint(edge.source, edge.sourceHandle ?? '', 'source');
      const to = portPoint(edge.target, edge.targetHandle ?? '', 'target');
      if (!from || !to) continue;
      const path = wirePath(from, to);
      const group = svg('g', { class: `wf-wire${edge.id === editor.selectedEdgeId ? ' is-selected' : ''}${animate && isExecEdge(current, edge) ? ' is-animated' : ''}`, 'data-edge': edge.id });
      group.append(svg('path', { d: path, class: 'wf-wire__hit' }), svg('path', { d: path, class: 'wf-wire__path' }));
      editor.wires.append(group);
    }
  }

  Object.assign(editor, { drawEdgesSoon, portPoint, svg, drawEdges });
}
