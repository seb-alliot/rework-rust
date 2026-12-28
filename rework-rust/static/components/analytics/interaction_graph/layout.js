// Where each member of the graph stands: Fruchterman-Reingold around the five most
// active ones.
export const WIDTH = 1400;
export const HEIGHT = 850;
const EDGE_CAP = 250;

/** Each pair of members as one link, with what it is mostly made of. */
export function groupEdges(edges) {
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

export const strongest = (list) =>
  (list.length <= EDGE_CAP ? list : [...list].sort((a, b) => b.totalCount - a.totalCount).slice(0, EDGE_CAP));

/** Where each member stands. */
export function layout(nodes, edges) {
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
