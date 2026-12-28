// Who a member talks with: a graph laid out once by forces, to move, zoom and
// open, as `InteractionTree.svelte`.
import { openPage } from 'kotbo/show';

const SVG = 'http://www.w3.org/2000/svg';
const STEPS = 300;
const FARTHEST = 0.3;
const CLOSEST = 3;
/** Under it, a press that moved is still a click. */
const CLICK_MOVE = 6;

const sum = (values) => values.reduce((total, value) => total + value, 0);
const strongest = (values) => Math.max(1, ...values);

function draw(kind, attributes = {}, ...children) {
  const element = document.createElementNS(SVG, kind);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  element.append(...children);
  return element;
}

/** The interactions of two members, in one line. */
function grouped(edges) {
  const pairs = new Map();
  for (const { from, to, type, count } of edges) {
    const key = [from, to].toSorted().join('-');
    if (!pairs.has(key)) pairs.set(key, { from, to, mention: 0, reply: 0, reaction: 0, total: 0, most: 0, kind: 'mention' });
    const pair = pairs.get(key);
    pair[type] += count;
    pair.total += count;
    if (count > pair.most) Object.assign(pair, { most: count, kind: type });
  }
  return [...pairs.values()];
}

/** Places the members in `width` × `height`: they push one another away, those
    who talk together come closer. */
function place(members, pairs, center, width, height) {
  const middle = { x: width / 2, y: height / 2 };
  const weights = new Map(members.map(({ id }) => [id, sum(pairs.filter(({ from, to }) => from === id || to === id).map(({ total }) => total))]));
  const heaviest = strongest(weights.values());
  const nodes = members.map((member, index) => {
    const weight = weights.get(member.id);
    const isCenter = member.id === center.id;
    const angle = (index / members.length) * 2 * Math.PI + (Math.random() - 0.5) * 0.5;
    const away = isCenter ? 0 : 80 + Math.random() * Math.min(width, height) * 0.3;
    return {
      ...member,
      isCenter,
      strength: weight / heaviest,
      radius: isCenter ? 28 : Math.max(12, 10 + (weight / heaviest) * 18),
      x: middle.x + Math.cos(angle) * away,
      y: middle.y + Math.sin(angle) * away,
    };
  });
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const links = pairs.filter(({ from, to }) => byId.has(from) && byId.has(to)).map((pair) => ({ a: byId.get(pair.from), b: byId.get(pair.to), total: pair.total }));
  const tightest = strongest(links.map(({ total }) => total));
  const scale = Math.min(width, height) / 600;
  const usual = (70 + members.length * 2.5) * scale;
  const push = 2500 * scale * scale;

  for (let step = 0; step < STEPS; step += 1) {
    const cooling = (1 - step / STEPS) ** 2;
    for (const node of nodes) Object.assign(node, { vx: 0, vy: 0 });
    nodes.forEach((a, index) => {
      for (const b of nodes.slice(index + 1)) {
        const [dx, dy] = [b.x - a.x, b.y - a.y];
        const apart = Math.hypot(dx, dy) || 0.1;
        const force = push / apart ** 2 + Math.max(0, a.radius + b.radius + 15 - apart) * 2;
        a.vx -= (dx / apart) * force;
        a.vy -= (dy / apart) * force;
        b.vx += (dx / apart) * force;
        b.vy += (dy / apart) * force;
      }
    });
    for (const { a, b, total } of links) {
      const [dx, dy] = [b.x - a.x, b.y - a.y];
      const apart = Math.hypot(dx, dy) || 0.1;
      const strength = total / tightest;
      const force = (apart - usual * (1 - strength * 0.5)) * 0.04 * (1 + strength);
      a.vx += (dx / apart) * force;
      a.vy += (dy / apart) * force;
      b.vx -= (dx / apart) * force;
      b.vy -= (dy / apart) * force;
    }
    const fastest = 15 * cooling + 0.5;
    for (const node of nodes) {
      if (node.isCenter) continue;
      node.vx += (middle.x - node.x) * 0.003;
      node.vy += (middle.y - node.y) * 0.003;
      const slowed = Math.min(1, fastest / (Math.hypot(node.vx, node.vy) || 1));
      const edge = node.radius + 10;
      node.x = Math.max(edge, Math.min(width - edge, node.x + node.vx * slowed * cooling));
      node.y = Math.max(edge, Math.min(height - edge, node.y + node.vy * slowed * cooling));
    }
  }
  return byId;
}

/** The curve between two members, from the edge of one to that of the other. */
function curveOf({ from, to }, byId) {
  const [a, b] = [byId.get(from), byId.get(to)];
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const apart = Math.hypot(dx, dy) || 1;
  const [ux, uy] = [dx / apart, dy / apart];
  const start = { x: a.x + ux * a.radius, y: a.y + uy * a.radius };
  const end = { x: b.x - ux * b.radius, y: b.y - uy * b.radius };
  const side = sum([...(from + to)].map((letter) => letter.charCodeAt(0))) % 2 === 0 ? 1 : -1;
  const bend = Math.min(apart * 0.15, 30) * side;
  const way = Math.sign((end.x - start.x) * ux + (end.y - start.y) * uy) || 1;
  const [x, y] = [(start.x + end.x) / 2 - uy * bend * way, (start.y + end.y) / 2 + ux * bend * way];
  return `M ${start.x} ${start.y} Q ${x} ${y} ${end.x} ${end.y}`;
}

const initials = (label) => label.slice(0, 2).toUpperCase();

function drawNode(node) {
  const { radius, label, avatar } = node;
  const half = Math.max(40, label.length * 3.5) + 8;
  const clip = `interaction-clip-${node.id}`;
  const face = avatar
    ? draw('image', { href: avatar, x: -radius, y: -radius, width: radius * 2, height: radius * 2, 'clip-path': `url(#${clip})`, preserveAspectRatio: 'xMidYMid slice', crossorigin: 'anonymous' })
    : draw('g', {}, draw('circle', { r: radius - 1.5, class: 'interaction-node__blank' }), draw('text', { dy: '0.35em', 'font-size': Math.max(9, radius * 0.55), class: 'interaction-node__initials' }, initials(label)));
  return draw(
    'g',
    { transform: `translate(${node.x}, ${node.y})`, class: `interaction-node${node.isCenter ? ' is-center' : ''}`, tabindex: 0, role: 'button', 'aria-label': label },
    draw('circle', { r: radius + 6, class: 'interaction-node__glow' }),
    ...(node.isCenter ? [] : [draw('circle', { r: radius + 2, class: 'interaction-node__ring', 'stroke-opacity': 0.15 + node.strength * 0.4 })]),
    draw('circle', { r: radius, class: 'interaction-node__base' }),
    draw('clipPath', { id: clip }, draw('circle', { r: radius - 1.5 })),
    face,
    draw(
      'g',
      { transform: `translate(0, ${radius + 14})`, class: 'interaction-node__label' },
      draw('rect', { x: -half, y: -9, width: half * 2, height: 18, rx: 9 }),
      draw('text', { dy: '0.35em' }, label),
    ),
  );
}

function start(tree) {
  if (tree.dataset.isDressed !== undefined) return;
  tree.dataset.isDressed = '';
  const { nodes: members, edges } = JSON.parse(tree.dataset.graph);
  if (!members.length) return;
  const said = JSON.parse(tree.dataset.said);
  const part = (name) => tree.querySelector(`[data-part="${name}"]`);
  const svg = tree.querySelector('svg');
  const pairs = grouped(edges);
  const center = members.find(({ type }) => type === 'user') ?? members[0];
  const canvas = draw('g');
  svg.append(canvas);
  part('counted').textContent = said.counted.replace('{connections}', pairs.length);

  let byId = new Map();
  let nodes = new Map();
  let lines = [];
  let picked = null;
  const seen = { x: 0, y: 0, zoom: 1 };
  const look = () => canvas.setAttribute('transform', `translate(${seen.x}, ${seen.y}) scale(${seen.zoom})`);
  const zoomBy = (factor) => {
    seen.zoom = Math.max(FARTHEST, Math.min(CLOSEST, seen.zoom * factor));
    look();
  };

  /** Dims whoever doesn't talk with the member `id`; nobody without one. */
  const hover = (id) => {
    const near = new Set([id, ...pairs.flatMap(({ from, to }) => (from === id ? [to] : to === id ? [from] : []))]);
    for (const [other, node] of nodes) {
      node.classList.toggle('is-dimmed', id !== null && !near.has(other));
      node.classList.toggle('is-hovered', other === id);
    }
    for (const { pair, line } of lines) {
      const isHeld = pair.from === id || pair.to === id;
      line.classList.toggle('is-dimmed', id !== null && !isHeld);
      line.classList.toggle('is-lit', isHeld);
    }
  };

  const showPair = (pair) => {
    part('edge').hidden = !pair || picked !== null;
    if (!pair) return;
    part('between').textContent = `${byId.get(pair.from).label} → ${byId.get(pair.to).label}`;
    for (const item of part('edge').querySelectorAll('[data-edge]')) {
      item.hidden = !pair[item.dataset.edge];
      item.querySelector('span').textContent = pair[item.dataset.edge];
    }
  };

  const pick = (id) => {
    picked = id;
    for (const [other, node] of nodes) node.classList.toggle('is-picked', other === id);
    part('detail').hidden = id === null;
    if (id === null) return;
    part('edge').hidden = true;
    const { label, avatar } = byId.get(id);
    const theirs = pairs.filter(({ from, to }) => from === id || to === id);
    part('avatar').hidden = !avatar;
    if (avatar) part('avatar').src = avatar;
    part('initials').hidden = Boolean(avatar);
    part('initials').textContent = initials(label);
    part('name').textContent = label;
    part('role').textContent = id === center.id ? said.center : said.role.replace('{count}', theirs.length);
    for (const kind of ['mention', 'reply', 'reaction', 'total']) part(kind).textContent = sum(theirs.map((pair) => pair[kind]));
  };

  let pressed = null;
  const open = (id) => {
    pick(picked === id ? null : id);
    // The file of the others opens at once, as from everywhere.
    if (id === center.id) return;
    const address = `${tree.dataset.members}${id}/case`;
    if (tree.closest('[data-sheet-window]')) tree.dispatchEvent(new CustomEvent('sheet:open', { bubbles: true, detail: { address } }));
    else openPage(address);
  };

  const redraw = () => {
    const { width, height } = tree.getBoundingClientRect();
    if (!width || !height) return;
    byId = place(members, pairs, center, width, height);
    const most = strongest(pairs.map(({ total }) => total));
    lines = pairs.filter(({ from, to }) => byId.has(from) && byId.has(to)).map((pair) => {
      const strength = pair.total / most;
      const isAside = pair.from !== center.id && pair.to !== center.id;
      const line = draw('path', {
        d: curveOf(pair, byId),
        class: `interaction-edge is-${pair.kind}`,
        'stroke-width': isAside ? 1 + strength * 2 : 1.5 + strength * 3.5,
        'stroke-opacity': isAside ? 0.15 : 0.2 + strength * 0.3,
      });
      line.addEventListener('mouseenter', () => {
        line.classList.add('is-lit');
        showPair(pair);
      });
      line.addEventListener('mouseleave', () => {
        line.classList.remove('is-lit');
        showPair(null);
      });
      return { pair, line };
    });
    nodes = new Map([...byId].map(([id, member]) => {
      const node = drawNode(member);
      node.addEventListener('mouseenter', () => hover(id));
      node.addEventListener('mouseleave', () => hover(null));
      node.addEventListener('click', ({ clientX, clientY }) => {
        if (!pressed || Math.hypot(clientX - pressed.x, clientY - pressed.y) < CLICK_MOVE) open(id);
      });
      node.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        event.preventDefault();
        open(id);
      });
      return [id, node];
    }));
    canvas.replaceChildren(...lines.map(({ line }) => line), ...nodes.values());
    if (picked) pick(picked);
  };

  svg.addEventListener('pointerdown', (event) => {
    if (event.button !== 0) return;
    pressed = { x: event.clientX, y: event.clientY };
    if (event.target.closest('.interaction-node')) return;
    const from = { x: event.clientX - seen.x, y: event.clientY - seen.y };
    svg.classList.add('is-moving');
    const move = ({ clientX, clientY }) => {
      Object.assign(seen, { x: clientX - from.x, y: clientY - from.y });
      look();
    };
    const stop = new AbortController();
    addEventListener('pointermove', move, { signal: stop.signal });
    for (const ends of ['pointerup', 'pointercancel']) {
      addEventListener(ends, () => {
        svg.classList.remove('is-moving');
        stop.abort();
      }, { signal: stop.signal });
    }
  });
  svg.addEventListener('wheel', (event) => {
    event.preventDefault();
    zoomBy(event.deltaY < 0 ? 1.1 : 1 / 1.1);
  }, { passive: false });
  tree.addEventListener('click', ({ target }) => {
    if (target.closest('[data-part="closes"]')) return pick(null);
    const zoom = target.closest('[data-zoom]')?.dataset.zoom;
    if (zoom === 'in') zoomBy(1.25);
    else if (zoom === 'out') zoomBy(1 / 1.25);
    else if (zoom === 'reset') {
      Object.assign(seen, { x: 0, y: 0, zoom: 1 });
      look();
      pick(null);
      hover(null);
    }
  });
  new ResizeObserver(redraw).observe(tree);
}

const startAll = (within) => within.querySelectorAll('.interaction-tree').forEach(start);
startAll(document);
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
