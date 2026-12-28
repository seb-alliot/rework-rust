// The graph of the interactions of Analytics: who mentions, answers and reacts
// to whom. Laid out once (Fruchterman-Reingold around the five most active
// members), then moved, zoomed, filtered by kind of link and searched. A member
// picked shows its figures and the five it talks the most with.
import { drawMember } from './interaction_graph/drawn_member.js';
import { face, html, svg } from './interaction_graph/elements.js';
import { HEIGHT, WIDTH, groupEdges, layout, strongest } from './interaction_graph/layout.js';
import { followMoves } from './interaction_graph/moves.js';
import { profileIn } from './interaction_graph/profile.js';

const DEFAULT_ZOOM = 1.35;
const EDGE_COLORS = { mention: '#5865f2', reply: '#faa61a', reaction: '#f368e0' };

const started = new WeakSet();

function start(root) {
  if (started.has(root)) return;
  started.add(root);
  const { nodes, edges } = JSON.parse(root.dataset.graph);
  const canvas = root.querySelector('[data-graph-canvas]');
  const view = root.querySelector('[data-graph-view]');
  const edgeLayer = root.querySelector('[data-graph-edges]');
  const nodeLayer = root.querySelector('[data-graph-nodes]');
  const search = root.querySelector('[data-graph-search]');
  const results = root.querySelector('[data-graph-results]');

  const grouped = groupEdges(edges);
  const placed = layout(nodes, grouped);
  const byId = new Map(placed.map((node) => [node.id, node]));

  const adjacency = new Map();
  const link = (a, b, count) => {
    if (!adjacency.has(a)) adjacency.set(a, new Map());
    adjacency.get(a).set(b, (adjacency.get(a).get(b) || 0) + count);
  };
  for (const edge of edges) {
    link(edge.from, edge.to, edge.count);
    link(edge.to, edge.from, edge.count);
  }

  const state = {
    zoom: DEFAULT_ZOOM,
    panX: (WIDTH / 2) * (1 - DEFAULT_ZOOM),
    panY: (HEIGHT / 2) * (1 - DEFAULT_ZOOM),
    selected: null,
    hovered: null,
    filter: 'all',
  };

  const place = () => view.setAttribute('transform', `translate(${state.panX}, ${state.panY}) scale(${state.zoom})`);

  // The links: a curve from the edge of a member to the edge of the other.
  let drawnEdges = [];
  function drawEdges() {
    const shown = strongest(state.filter === 'all' ? grouped : grouped.filter((edge) => edge.strongestType === state.filter));
    drawnEdges = [];
    for (const edge of shown) {
      const from = byId.get(edge.from);
      const to = byId.get(edge.to);
      if (!from || !to) continue;
      const dx = to.x - from.x;
      const dy = to.y - from.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 1;
      const ux = dx / dist;
      const uy = dy / dist;
      const sx = from.x + ux * from.radius;
      const sy = from.y + uy * from.radius;
      const tx = to.x - ux * to.radius;
      const ty = to.y - uy * to.radius;
      const curve = Math.min(22, dist * 0.1);
      const cx = (sx + tx) / 2 - uy * curve;
      const cy = (sy + ty) / 2 + ux * curve;
      const path = svg('path', {
        d: `M ${sx} ${sy} Q ${cx} ${cy} ${tx} ${ty}`,
        fill: 'none',
        stroke: EDGE_COLORS[edge.strongestType] ?? EDGE_COLORS.mention,
        class: 'igraph__edge',
      });
      drawnEdges.push({ edge, path });
    }
    edgeLayer.replaceChildren(...drawnEdges.map(({ path }) => path));
    lightEdges();
  }

  function lightEdges() {
    for (const { edge, path } of drawnEdges) {
      const isHovered = state.hovered === edge.from || state.hovered === edge.to;
      const isDimmed = state.hovered ? !isHovered : false;
      path.setAttribute('stroke-width', isHovered ? 4 : Math.min(1.5 + edge.totalCount * 0.4, 6));
      path.setAttribute('stroke-opacity', isDimmed ? 0.05 : isHovered ? 0.95 : 0.65);
      if (isHovered) path.setAttribute('filter', 'url(#igraph-glow)');
      else path.removeAttribute('filter');
    }
  }

  const drawnNodes = new Map();
  for (const node of placed) {
    const drawn = drawMember(node);
    drawn.group.addEventListener('mouseover', () => hover(node.id));
    drawn.group.addEventListener('mouseout', () => hover(null));
    drawn.group.addEventListener('click', (event) => {
      event.stopPropagation();
      if (state.selected === node.id) select(null);
      else focus(node.id);
    });
    nodeLayer.append(drawn.group);
    drawnNodes.set(node.id, drawn);
  }

  function lightNodes() {
    const neighbours = state.hovered ? adjacency.get(state.hovered) : null;
    for (const { node, group, halo, label, pill, name } of drawnNodes.values()) {
      const isSelected = state.selected === node.id;
      const isHovered = state.hovered === node.id;
      const isNeighbour = neighbours?.has(node.id) ?? false;
      group.setAttribute('opacity', state.hovered && !isHovered && !isNeighbour ? 0.12 : 1);
      halo.style.display = isSelected || isHovered ? '' : 'none';
      label.style.display = node.isHub || isSelected || isHovered || isNeighbour ? '' : 'none';
      pill.setAttribute('stroke', isSelected ? '#1877f2' : 'rgba(255, 255, 255, 0.05)');
      name.setAttribute('fill', isSelected ? '#1877f2' : isHovered ? '#f1f5f9' : '#cbd5e1');
      name.setAttribute('font-weight', node.isHub || isSelected ? '700' : '500');
    }
  }

  function hover(id) {
    state.hovered = id;
    lightEdges();
    lightNodes();
  }

  const showProfile = profileIn(root, { edges, byId, adjacency, focus });

  function select(id) {
    state.selected = id;
    lightNodes();
    showProfile(id);
  }

  /** Brings a member to the middle and picks it. */
  function focus(id) {
    const node = byId.get(id);
    if (!node) return;
    const cw = canvas.clientWidth || 800;
    const ch = canvas.clientHeight || 550;
    state.zoom = 1.35;
    state.panX = cw / 2 - node.x * state.zoom;
    state.panY = ch / 2 - node.y * state.zoom;
    place();
    select(id);
  }

  followMoves({ root, canvas, state, place });

  root.addEventListener('click', ({ target }) => {
    const zoom = target.closest('[data-graph-zoom]')?.dataset.graphZoom;
    if (zoom === 'in') state.zoom = Math.min(state.zoom * 1.25, 2.5);
    if (zoom === 'out') state.zoom = Math.max(state.zoom / 1.25, 0.4);
    if (zoom === 'reset') {
      state.zoom = DEFAULT_ZOOM;
      state.panX = (WIDTH / 2) * (1 - DEFAULT_ZOOM);
      state.panY = (HEIGHT / 2) * (1 - DEFAULT_ZOOM);
      select(null);
    }
    if (zoom) place();

    const filter = target.closest('[data-graph-filter]');
    if (filter) {
      state.filter = filter.dataset.graphFilter;
      for (const button of root.querySelectorAll('[data-graph-filter]')) button.setAttribute('aria-pressed', String(button === filter));
      drawEdges();
    }
    const focused = target.closest('[data-graph-focuses]');
    if (focused) focus(focused.dataset.graphFocuses);
    if (target.closest('[data-graph-unselects]')) select(null);
  });

  search.addEventListener('input', () => {
    const asked = search.value.trim().toLowerCase();
    const found = asked ? nodes.filter((node) => node.label.toLowerCase().includes(asked)).slice(0, 5) : [];
    results.hidden = found.length === 0;
    results.replaceChildren(...found.map((node) => {
      const button = html('button', 'igraph__result');
      button.type = 'button';
      button.append(face(node, 'igraph__face--xs'), html('span', '', node.label));
      button.addEventListener('click', () => {
        focus(node.id);
        search.value = '';
        results.hidden = true;
        results.replaceChildren();
      });
      return button;
    }));
  });

  place();
  drawEdges();
  lightNodes();
}

const startAll = (within) => within.querySelectorAll('[data-interaction-graph]').forEach(start);
startAll(document);
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
