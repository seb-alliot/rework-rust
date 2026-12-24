// The graph of the interactions of Analytics: who mentions, answers and reacts
// to whom. Laid out once (Fruchterman-Reingold around the five most active
// members), then moved, zoomed, filtered by kind of link and searched. A member
// picked shows its figures and the five it talks the most with.
const WIDTH = 1400;
const HEIGHT = 850;
const DEFAULT_ZOOM = 1.35;
const EDGE_CAP = 250;
const SVG = 'http://www.w3.org/2000/svg';
const STATUS_COLORS = { online: '#42b72a', idle: '#faa61a', dnd: '#f04747', offline: '#747f8d' };
const EDGE_COLORS = { mention: '#5865f2', reply: '#faa61a', reaction: '#f368e0' };

const statusColor = (status) => STATUS_COLORS[status] ?? STATUS_COLORS.offline;
const initials = (label) => label.slice(0, 2).toUpperCase();

function svg(name, attributes = {}, text) {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  if (text !== undefined) element.textContent = text;
  return element;
}

function html(name, className, text) {
  const element = document.createElement(name);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

/** Each pair of members as one link, with what it is mostly made of. */
function groupEdges(edges) {
  const pairs = new Map();
  for (const edge of edges) {
    const key = edge.from < edge.to ? `${edge.from}-${edge.to}` : `${edge.to}-${edge.from}`;
    let pair = pairs.get(key);
    if (!pair) {
      pair = { from: edge.from, to: edge.to, totalCount: 0, strongestType: 'mention', maxCount: 0 };
      pairs.set(key, pair);
    }
    pair.totalCount += edge.count;
    if (edge.count > pair.maxCount) {
      pair.maxCount = edge.count;
      pair.strongestType = edge.kind;
    }
  }
  return [...pairs.values()];
}

const strongest = (list) =>
  (list.length <= EDGE_CAP ? list : [...list].sort((a, b) => b.totalCount - a.totalCount).slice(0, EDGE_CAP));

/** Where each member stands. */
function layout(nodes, edges) {
  if (nodes.length === 0) return [];
  const cx = WIDTH / 2;
  const cy = HEIGHT / 2;
  const N = nodes.length;
  const kFR = 1.3 * Math.sqrt((WIDTH * HEIGHT) / N);
  const sorted = [...nodes].sort((a, b) => b.activity - a.activity);
  const maxActivity = sorted[0]?.activity || 1;
  const sizeFactor = N > 120 ? 0.65 : N > 70 ? 0.85 : 1.0;

  const adjacency = new Map();
  const link = (a, b, count) => {
    let neighbours = adjacency.get(a);
    if (!neighbours) {
      neighbours = new Map();
      adjacency.set(a, neighbours);
    }
    neighbours.set(b, (neighbours.get(b) || 0) + count);
  };
  for (const edge of edges) {
    link(edge.from, edge.to, edge.totalCount);
    link(edge.to, edge.from, edge.totalCount);
  }

  // The five most active are the centres of the communities.
  const kHubs = Math.min(5, sorted.length);
  const hubs = sorted.slice(0, kHubs);
  const hubIds = hubs.map((hub) => hub.id);
  const hubIdSet = new Set(hubIds);
  const hubSizes = new Map(hubIds.map((id) => [id, 0]));
  const nodeHub = new Map();

  for (const node of sorted.slice(kHubs)) {
    let bestHubId = '';
    let maxCount = -1;
    const neighbours = adjacency.get(node.id);
    if (neighbours) {
      for (const hubId of hubIds) {
        const count = neighbours.get(hubId);
        if (count !== undefined && count > maxCount) {
          maxCount = count;
          bestHubId = hubId;
        }
      }
    }
    if (!bestHubId) {
      let minSize = Infinity;
      bestHubId = hubIds[0] || '';
      for (const hubId of hubIds) {
        const size = hubSizes.get(hubId) ?? 0;
        if (size < minSize) {
          minSize = size;
          bestHubId = hubId;
        }
      }
    }
    nodeHub.set(node.id, bestHubId);
    hubSizes.set(bestHubId, (hubSizes.get(bestHubId) ?? 0) + 1);
  }

  const hubPositions = new Map();
  hubs.forEach((hub, index) => {
    const angle = (index / kHubs) * 2 * Math.PI - Math.PI / 2;
    const R = Math.min(WIDTH, HEIGHT) * 0.34;
    hubPositions.set(hub.id, { x: cx + R * Math.cos(angle), y: cy + R * Math.sin(angle) });
  });

  // Everyone starts near its hub, on a spiral.
  const work = sorted.map((node, i) => {
    const isHub = hubIdSet.has(node.id);
    const hubId = isHub ? node.id : (nodeHub.get(node.id) || '');
    const hubPos = hubPositions.get(hubId) || { x: cx, y: cy };
    const radius = Math.max(14, (14 + (node.activity / maxActivity) * 16) * sizeFactor);
    const angle = i * 0.25 * Math.PI;
    const r = 20 + i * 2.5;
    return {
      ...node,
      x: isHub ? hubPos.x : hubPos.x + r * Math.cos(angle),
      y: isHub ? hubPos.y : hubPos.y + r * Math.sin(angle),
      vx: 0,
      vy: 0,
      radius,
      isHub,
    };
  });
  const byId = new Map(work.map((node) => [node.id, node]));

  const hubPulls = [];
  for (const node of work) {
    if (node.isHub) continue;
    const hubNode = byId.get(nodeHub.get(node.id));
    if (hubNode) hubPulls.push([node, hubNode]);
  }
  const links = [];
  for (const edge of strongest(edges)) {
    const n1 = byId.get(edge.from);
    const n2 = byId.get(edge.to);
    if (n1 && n2) links.push([n1, n2, Math.min(1.5, 0.8 + edge.totalCount * 0.15)]);
  }

  // Fewer passes on the large graphs: pushing apart is in N².
  const iterations = N > 400 ? 45 : N > 150 ? 70 : 100;
  for (let iter = 0; iter < iterations; iter++) {
    const temp = (iterations - iter) / iterations;
    for (const n of work) {
      n.vx = 0;
      n.vy = 0;
    }
    for (let i = 0; i < work.length; i++) {
      const n1 = work[i];
      for (let j = i + 1; j < work.length; j++) {
        const n2 = work[j];
        const dx = n2.x - n1.x;
        const dy = n2.y - n1.y;
        const dist = Math.sqrt(dx * dx + dy * dy) || 0.1;
        const minDist = n1.radius + n2.radius + 36;
        let fr = (kFR * kFR) / dist;
        if (dist < minDist) fr += (minDist - dist) * 1.5;
        const fx = (dx / dist) * fr;
        const fy = (dy / dist) * fr;
        n1.vx -= fx;
        n1.vy -= fy;
        n2.vx += fx;
        n2.vy += fy;
      }
    }
    for (const [n1, n2, strength] of links) {
      const dx = n2.x - n1.x;
      const dy = n2.y - n1.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 0.1;
      const fa = ((dist * dist) / kFR) * 0.08 * strength;
      const fx = (dx / dist) * fa;
      const fy = (dy / dist) * fa;
      n1.vx += fx;
      n1.vy += fy;
      n2.vx -= fx;
      n2.vy -= fy;
    }
    for (const [node, hubNode] of hubPulls) {
      const dx = hubNode.x - node.x;
      const dy = hubNode.y - node.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 0.1;
      const fa = ((dist * dist) / kFR) * 0.035;
      node.vx += (dx / dist) * fa;
      node.vy += (dy / dist) * fa;
    }
    for (const n of work) {
      const dx = cx - n.x;
      const dy = cy - n.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 0.1;
      n.vx += (dx / dist) * (dist * 0.012);
      n.vy += (dy / dist) * (dist * 0.012);
    }
    for (const n of work) {
      const d = Math.sqrt(n.vx * n.vx + n.vy * n.vy) || 0.1;
      const limit = Math.min(d, 40 * temp);
      n.x += (n.vx / d) * limit;
      n.y += (n.vy / d) * limit;
    }
  }
  return work;
}

function face(node, className) {
  const wrap = html('span', `igraph__face ${className}`);
  if (node?.avatar) {
    const image = html('img');
    image.crossOrigin = 'anonymous';
    image.alt = '';
    image.src = node.avatar;
    wrap.append(image);
  } else {
    const letters = html('span', '', initials(node?.label ?? ''));
    letters.setAttribute('aria-hidden', 'true');
    wrap.append(letters);
  }
  return wrap;
}

const started = new WeakSet();

function start(root) {
  if (started.has(root)) return;
  started.add(root);
  // The window outlives the graph, which htmx may replace.
  const onceGone = new AbortController();
  const { nodes, edges } = JSON.parse(root.dataset.graph);
  const canvas = root.querySelector('[data-graph-canvas]');
  const view = root.querySelector('[data-graph-view]');
  const edgeLayer = root.querySelector('[data-graph-edges]');
  const nodeLayer = root.querySelector('[data-graph-nodes]');
  const summary = root.querySelector('[data-graph-summary]');
  const profile = root.querySelector('[data-graph-profile]');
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

  // The members: an avatar ringed by its presence, its name under it.
  const drawnNodes = new Map();
  for (const node of placed) {
    const group = svg('g', { transform: `translate(${node.x}, ${node.y})`, class: 'igraph__node' });
    const halo = svg('circle', {
      r: node.radius + 5, fill: 'none', stroke: '#1877f2', 'stroke-width': 2.5, 'stroke-opacity': 0.85, class: 'igraph__halo',
    });
    group.append(halo, svg('circle', {
      r: node.radius, fill: '#18191a', stroke: statusColor(node.status), 'stroke-width': node.isHub ? 3 : 2,
    }));
    const inner = node.radius - 1.5;
    if (node.avatar) {
      group.append(svg('image', {
        href: node.avatar, x: -inner, y: -inner, width: inner * 2, height: inner * 2,
        'clip-path': 'url(#igraph-clip)', preserveAspectRatio: 'xMidYMid slice', crossorigin: 'anonymous',
      }));
    } else {
      group.append(
        svg('circle', { r: inner, fill: node.isHub ? 'url(#igraph-hub)' : 'url(#igraph-node)' }),
        svg('text', {
          'text-anchor': 'middle', dy: '0.3em', fill: '#f1f5f9', 'font-size': node.radius * 0.55, 'font-weight': 'bold', class: 'igraph__letters',
        }, initials(node.label)),
      );
    }
    group.append(svg('circle', {
      cx: node.radius * 0.7, cy: node.radius * 0.7, r: Math.max(4, node.radius * 0.2),
      fill: statusColor(node.status), stroke: '#18191a', 'stroke-width': 1.8,
    }));
    const fontSize = Math.max(8.5, node.radius * 0.42);
    const textWidth = Math.max(32, node.label.length * fontSize * 0.58);
    const label = svg('g', { transform: `translate(0, ${node.radius + fontSize + 4})`, class: 'igraph__label' });
    const pill = svg('rect', {
      x: -textWidth / 2 - 4, y: -fontSize / 2 - 3, width: textWidth + 8, height: fontSize + 6, rx: 4,
      fill: '#18191a', 'fill-opacity': 0.9, 'stroke-width': 0.8,
    });
    const name = svg('text', { 'text-anchor': 'middle', dy: '0.35em', 'font-size': fontSize, class: 'igraph__label-text' }, node.label);
    label.append(pill, name);
    group.append(label);
    group.addEventListener('mouseover', () => hover(node.id));
    group.addEventListener('mouseout', () => hover(null));
    group.addEventListener('click', (event) => {
      event.stopPropagation();
      if (state.selected === node.id) select(null);
      else focus(node.id);
    });
    nodeLayer.append(group);
    drawnNodes.set(node.id, { node, group, halo, label, pill, name });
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

  function statsOf(id) {
    const stats = { mention: 0, reply: 0, reaction: 0, total: 0 };
    for (const edge of edges) {
      if ((edge.from === id || edge.to === id) && edge.kind in stats) {
        stats[edge.kind] += edge.count;
        stats.total += edge.count;
      }
    }
    return stats;
  }

  function showProfile() {
    const node = state.selected ? byId.get(state.selected) : null;
    summary.hidden = Boolean(node);
    profile.hidden = !node;
    if (!node) return;
    const stats = statsOf(node.id);
    const avatar = profile.querySelector('[data-graph-avatar]');
    const letters = profile.querySelector('[data-graph-initials]');
    avatar.hidden = !node.avatar;
    letters.hidden = Boolean(node.avatar);
    if (node.avatar) avatar.src = node.avatar;
    letters.textContent = initials(node.label);
    for (const dot of profile.querySelectorAll('[data-graph-status-dot]')) dot.style.background = statusColor(node.status);
    profile.querySelector('[data-graph-name]').textContent = node.label;
    profile.querySelector('[data-graph-hub]').hidden = !node.isHub;
    profile.querySelector('[data-graph-status]').textContent = node.status_label;
    for (const count of profile.querySelectorAll('[data-graph-count]')) count.textContent = stats[count.dataset.graphCount];
    const file = profile.querySelector('[data-graph-file]');
    file.hidden = !node.file;
    if (node.file) file.href = node.file;

    const closest = [...(adjacency.get(node.id) ?? [])]
      .map(([id, count]) => ({ other: byId.get(id), id, count }))
      .sort((a, b) => b.count - a.count)
      .slice(0, 5);
    profile.querySelector('[data-graph-nobody]').hidden = closest.length > 0;
    profile.querySelector('[data-graph-interlocutors]').replaceChildren(...closest.map(({ other, id, count }) => {
      const button = html('button', 'igraph__interlocutor');
      button.type = 'button';
      const row = html('span', 'igraph__interlocutor-row');
      const portrait = face(other, 'igraph__face--sm');
      const dot = html('span', 'igraph__dot');
      dot.style.background = statusColor(other?.status);
      portrait.append(dot);
      const text = html('span', 'igraph__interlocutor-text');
      text.append(
        html('span', 'igraph__interlocutor-name', other?.label ?? root.dataset.fallback),
        html('span', 'igraph__interlocutor-count', root.dataset.countText.replace('{count}', count)),
      );
      row.append(portrait, text);
      const track = html('span', 'igraph__share');
      const fill = html('span');
      fill.style.width = `${Math.min(100, (count / stats.total) * 100)}%`;
      track.append(fill);
      button.append(row, track);
      button.addEventListener('click', () => focus(id));
      return button;
    }));
  }

  function select(id) {
    state.selected = id;
    lightNodes();
    showProfile();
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

  // Moved by dragging, with the mouse or a finger; zoomed with the wheel.
  let drag = null;
  canvas.addEventListener('mousedown', (event) => {
    if (event.button !== 0) return;
    drag = { x: event.clientX - state.panX, y: event.clientY - state.panY };
  });
  addEventListener('mousemove', (event) => {
    if (!root.isConnected) return onceGone.abort();
    if (!drag) return;
    state.panX = event.clientX - drag.x;
    state.panY = event.clientY - drag.y;
    place();
  }, { signal: onceGone.signal });
  addEventListener('mouseup', () => { drag = null; }, { signal: onceGone.signal });
  canvas.addEventListener('wheel', (event) => {
    event.preventDefault();
    state.zoom = event.deltaY < 0 ? Math.min(state.zoom * 1.1, 2.5) : Math.max(state.zoom / 1.1, 0.4);
    place();
  }, { passive: false });
  let touch = null;
  canvas.addEventListener('touchstart', ({ touches }) => {
    if (touches.length === 1) touch = { x: touches[0].clientX - state.panX, y: touches[0].clientY - state.panY };
  }, { passive: true });
  canvas.addEventListener('touchmove', ({ touches }) => {
    if (!touch || touches.length !== 1) return;
    state.panX = touches[0].clientX - touch.x;
    state.panY = touches[0].clientY - touch.y;
    place();
  }, { passive: true });
  canvas.addEventListener('touchend', () => { touch = null; });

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
