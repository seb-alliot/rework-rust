// The map of the suspects and their alts (`double_accounts.html`, tab
// `network`): a simple force layout, as `DoubleAccounts.svelte` drew it. Its
// nodes can be dragged; a link or a node tells what it is when hovered.
const SVG = 'http://www.w3.org/2000/svg';
const [WIDTH, HEIGHT, CX, CY] = [800, 500, 400, 250];

const say = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const made = (tag, attributes = {}, parent = null) => {
  const element = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  parent?.append(element);
  return element;
};
const html = (tag, className, text) => {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
};

// The map shown, `null` out of its tab.
let root = null;
let svg;
let tip;
let shownNodes = [];
let links = [];

let nodes = [];
let byId = new Map();
let dragged = null;
let running = false;

function place() {
  nodes = shownNodes.map((node) => ({ ...node, x: 200 + Math.random() * 400, y: 150 + Math.random() * 200, vx: 0, vy: 0 }));
  byId = new Map(nodes.map((node) => [node.id, node]));
}

/** One step of the layout. */
function step() {
  for (let i = 0; i < nodes.length; i++) {
    for (let j = i + 1; j < nodes.length; j++) {
      const [a, b] = [nodes[i], nodes[j]];
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const dist = Math.hypot(dx, dy) || 1;
      if (dist < 180) {
        const force = (180 - dist) * 0.05;
        a.vx -= (dx / dist) * force; a.vy -= (dy / dist) * force;
        b.vx += (dx / dist) * force; b.vy += (dy / dist) * force;
      }
    }
  }
  for (const link of links) {
    const [s, t] = [byId.get(link.source), byId.get(link.target)];
    if (!s || !t) continue;
    const dx = t.x - s.x;
    const dy = t.y - s.y;
    const dist = Math.hypot(dx, dy) || 1;
    const force = (dist - 140) * 0.04;
    s.vx += (dx / dist) * force; s.vy += (dy / dist) * force;
    t.vx -= (dx / dist) * force; t.vy -= (dy / dist) * force;
  }
  for (const node of nodes) {
    if (node === dragged) continue;
    node.vx += (CX - node.x) * 0.008;
    node.vy += (CY - node.y) * 0.008;
    node.x = Math.max(30, Math.min(WIDTH - 30, node.x + node.vx));
    node.y = Math.max(30, Math.min(HEIGHT - 30, node.y + node.vy));
    node.vx *= 0.82;
    node.vy *= 0.82;
  }
}

// ── Drawing ──
const lineOf = new Map();
const groupOf = new Map();

function showTip(content) {
  tip.replaceChildren(...content);
  tip.hidden = false;
}

function draw() {
  svg.replaceChildren();
  const defs = made('defs', {}, svg);
  const grid = made('pattern', { id: 'da-grid', width: 40, height: 40, patternUnits: 'userSpaceOnUse' }, defs);
  made('path', { d: 'M 40 0 L 0 0 0 40', class: 'da-network__grid' }, grid);
  made('rect', { width: '100%', height: '100%', fill: 'url(#da-grid)' }, svg);
  for (const link of links) {
    const [s, t] = [byId.get(link.source), byId.get(link.target)];
    if (!s || !t) continue;
    const line = made('line', { class: 'da-network__line', role: 'img', 'aria-label': say(root.dataset.linkAria, { source: s.label, target: t.label }) }, svg);
    line.addEventListener('mouseenter', () => {
      line.classList.add('is-hovered');
      const shown = [html('p', 'da-network__tip-title', root.dataset.proof), html('p', 'da-quiet', `${root.dataset.linkLabel} ${s.label} ↔ ${t.label}`)];
      if (link.reasons.length) {
        const list = html('ul');
        for (const reason of link.reasons) {
          const item = html('li');
          item.append(html('b', '', `[${reason.score}pts] `), reason.label);
          if (reason.detail) item.append(html('br'), html('span', 'da-quiet', reason.detail));
          list.append(item);
        }
        shown.push(list);
      } else shown.push(html('p', 'da-quiet', say(root.dataset.noDetail, { score: link.score })));
      showTip(shown);
    });
    line.addEventListener('mouseleave', () => { line.classList.remove('is-hovered'); tip.hidden = true; });
    lineOf.set(link, line);
  }
  for (const node of nodes) {
    const size = node.kind === 'suspect' ? 22 : 16;
    const group = made('g', { class: `da-network__node da-network__node--${node.kind}` }, svg);
    made('circle', { r: size + 2, class: 'da-network__ring' }, group);
    made('circle', { r: size, class: 'da-network__disc' }, group);
    if (node.avatar) {
      const clip = made('clipPath', { id: `da-clip-${node.id}` }, group);
      made('circle', { r: size }, clip);
      made('image', { href: node.avatar, x: -size, y: -size, width: size * 2, height: size * 2, 'clip-path': `url(#da-clip-${node.id})`, crossorigin: 'anonymous' }, group);
    } else {
      made('text', { 'text-anchor': 'middle', dy: '.3em', class: 'da-network__initials', 'font-size': node.kind === 'suspect' ? 12 : 9 }, group).textContent = node.label.slice(0, 2).toUpperCase();
    }
    made('text', { y: size + 14, 'text-anchor': 'middle', class: 'da-network__label' }, group).textContent = node.label;
    group.addEventListener('pointerdown', (event) => { dragged = node; svg.setPointerCapture(event.pointerId); });
    group.addEventListener('mouseenter', () => {
      group.classList.add('is-hovered');
      const card = html('div', 'da-network__who');
      if (node.avatar) {
        const image = html('img');
        Object.assign(image, { src: node.avatar, alt: node.label, crossOrigin: 'anonymous' });
        card.append(image);
      }
      const words = html('div');
      words.append(
        html('p', 'da-network__tip-title', node.label),
        html('p', 'da-quiet da-mono', `ID: ${node.id}`),
        html('p', node.kind === 'suspect' ? 'da-network__suspect' : 'da-network__alt', node.kind === 'suspect' ? say(root.dataset.suspectScore, { score: node.score }) : root.dataset.alt),
      );
      card.append(words);
      showTip([card]);
    });
    group.addEventListener('mouseleave', () => { group.classList.remove('is-hovered'); tip.hidden = true; });
    groupOf.set(node, group);
  }
}

function render() {
  for (const [link, line] of lineOf) {
    const [s, t] = [byId.get(link.source), byId.get(link.target)];
    line.setAttribute('x1', s.x); line.setAttribute('y1', s.y);
    line.setAttribute('x2', t.x); line.setAttribute('y2', t.y);
  }
  for (const [node, group] of groupOf) group.setAttribute('transform', `translate(${node.x}, ${node.y})`);
}

function tick() {
  // Another tab took its place.
  if (!root.isConnected) running = false;
  if (!running) return;
  step();
  render();
  requestAnimationFrame(tick);
}

function start() {
  lineOf.clear();
  groupOf.clear();
  place();
  draw();
  if (!running && nodes.length) {
    running = true;
    requestAnimationFrame(tick);
  }
}

function drag(event) {
  if (!dragged) return;
  const box = svg.getBoundingClientRect();
  dragged.x = ((event.clientX - box.left) / box.width) * WIDTH;
  dragged.y = ((event.clientY - box.top) / box.height) * HEIGHT;
  dragged.vx = 0;
  dragged.vy = 0;
}

/** Draws the map of `within`, a tab just shown. */
function open(within) {
  const found = within.querySelector('[data-network]');
  if (!found || found === root) return;
  root = found;
  dragged = null;
  svg = root.querySelector('.da-network__svg');
  tip = root.querySelector('[data-tip]');
  ({ nodes: shownNodes, links } = JSON.parse(root.querySelector('[data-network-data]').textContent));
  svg.addEventListener('pointermove', drag);
  for (const type of ['pointerup', 'pointercancel', 'pointerleave']) svg.addEventListener(type, () => { dragged = null; });
  root.querySelector('[data-reorganize]').addEventListener('click', start);
  start();
}

// The layout stops while the page is hidden, and goes on when it comes back.
document.addEventListener('visibilitychange', () => {
  const isGoing = running;
  running = !document.hidden && nodes.length > 0 && Boolean(root?.isConnected);
  if (running && !isGoing) requestAnimationFrame(tick);
});
document.addEventListener('kotbo:added', ({ target }) => open(target));
open(document);
