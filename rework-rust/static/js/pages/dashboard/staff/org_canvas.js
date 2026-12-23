// The free canvas of the chart, as `OrgCanvas.svelte` keeps it: cards and frames
// moved with the mouse, a finger or the arrow keys, lines drawn between poles.
// Where they stand is saved apart (`/staff/org-canvas`); only a pole's parent
// is real data.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { canAttach, moveHierarchy } from 'kotbo/staff-moves';

const board = document.querySelector('[data-org-board]');
if (board?.dataset.edits === 'true') {
  const texts = board.dataset;
  const server = board.dataset.server;
  const canvas = JSON.parse(board.dataset.saved);
  // `{id, name, parent, sort}`, for a move of a pole.
  const poles = JSON.parse(board.dataset.parents);
  const stage = board.querySelector('[data-stage]');
  const lines = board.querySelector('[data-lines]');
  const status = board.querySelector('[data-status]');
  const CARD_WIDTH = 200;
  const CARD_HEIGHT = 84;
  const WIDTH = stage.offsetWidth;
  const HEIGHT = stage.offsetHeight;
  const SVG = 'http://www.w3.org/2000/svg';

  // ── Saving ──
  let timer;
  function persist() {
    clearTimeout(timer);
    timer = setTimeout(() => send('PUT', `${server}/org-canvas`, { canvas }).catch(() => notices.error(texts.saveFailedText)), 600);
  }
  // Each move of the bot's own data reads the page again.
  async function moved(move) {
    try {
      if (!(await move())) return;
    } catch {
      notices.error(texts.failedText);
    }
    location.reload();
  }

  // ── Where things stand ──
  const cardOf = (id) => stage.querySelector(`[data-node="${id}"]`);
  const spotOf = (id) => {
    const card = cardOf(id);
    return { x: card.offsetLeft, y: card.offsetTop };
  };
  const clamp = (value, most) => Math.min(most, Math.max(0, Math.round(value)));
  // As `data-style` drew them: the rules of the page refuse a `style` written in it.
  function place(element, { x, y, w, h }) {
    element.style.setProperty('--x', `${x}px`);
    element.style.setProperty('--y', `${y}px`);
    if (w !== undefined) {
      element.style.setProperty('--w', `${w}px`);
      element.style.setProperty('--h', `${h}px`);
    }
  }
  /** From the bottom of the upper card to the top of the lower one; side by side when level. */
  function path(from, to) {
    const fromX = from.x + CARD_WIDTH / 2;
    const toX = to.x + CARD_WIDTH / 2;
    if (to.y > from.y + CARD_HEIGHT) {
      const fromY = from.y + CARD_HEIGHT;
      return `M${fromX},${fromY} V${(fromY + to.y) / 2} H${toX} V${to.y}`;
    }
    if (from.y > to.y + CARD_HEIGHT) {
      const toY = to.y + CARD_HEIGHT;
      return `M${fromX},${from.y} V${(toY + from.y) / 2} H${toX} V${toY}`;
    }
    const left = from.x < to.x;
    const y = from.y + CARD_HEIGHT / 2;
    return `M${left ? from.x + CARD_WIDTH : from.x},${y} H${left ? to.x : to.x + CARD_WIDTH}`;
  }
  function redraw() {
    for (const edge of lines.querySelectorAll('[data-edge]')) {
      const drawn = path(spotOf(edge.dataset.from), spotOf(edge.dataset.to));
      for (const line of edge.querySelectorAll('path')) line.setAttribute('d', drawn);
    }
  }

  // ── Dragging ──
  let drag = null;
  const point = (event) => {
    const box = stage.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };
  stage.addEventListener('pointerdown', (event) => {
    if (event.target.closest('button')) return;
    const card = event.target.closest('[data-node]');
    const resize = event.target.closest('[data-resizes]');
    const grab = event.target.closest('[data-grabs]');
    if (card && linking) return pick(card.dataset.node);
    if (linking) return;
    const at = point(event);
    if (card) {
      const spot = spotOf(card.dataset.node);
      drag = { kind: 'node', element: card, id: card.dataset.node, dx: at.x - spot.x, dy: at.y - spot.y };
    } else if (resize) {
      const frame = resize.closest('[data-frame]');
      drag = { kind: 'resize', element: frame, frame: canvas.frames.find((each) => each.id === frame.dataset.frame) };
    } else if (grab) {
      const frame = grab.closest('[data-frame]');
      const saved = canvas.frames.find((each) => each.id === frame.dataset.frame);
      drag = { kind: 'frame', element: frame, frame: saved, dx: at.x - saved.x, dy: at.y - saved.y };
    } else return;
    (card ?? event.target).setPointerCapture(event.pointerId);
  });
  stage.addEventListener('pointermove', (event) => {
    if (!drag) return;
    const at = point(event);
    if (drag.kind === 'node') {
      const spot = { x: clamp(at.x - drag.dx, WIDTH - CARD_WIDTH), y: clamp(at.y - drag.dy, HEIGHT - CARD_HEIGHT) };
      canvas.nodes[drag.id] = spot;
      place(drag.element, spot);
      redraw();
    } else if (drag.kind === 'frame') {
      const { frame } = drag;
      frame.x = clamp(at.x - drag.dx, WIDTH - frame.w);
      frame.y = clamp(at.y - drag.dy, HEIGHT - frame.h);
      place(drag.element, frame);
    } else {
      const { frame } = drag;
      frame.w = Math.max(80, clamp(at.x - frame.x, WIDTH));
      frame.h = Math.max(60, clamp(at.y - frame.y, HEIGHT));
      place(drag.element, frame);
    }
  });
  const stop = () => {
    if (!drag) return;
    drag = null;
    persist();
  };
  stage.addEventListener('pointerup', stop);
  stage.addEventListener('pointercancel', stop);

  stage.addEventListener('keydown', (event) => {
    const card = event.target.closest('[data-node]');
    if (!card) return;
    if (linking && (event.key === 'Enter' || event.key === ' ')) {
      event.preventDefault();
      pick(card.dataset.node);
      return;
    }
    const step = event.shiftKey ? 40 : 10;
    const delta = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[event.key];
    if (!delta) return;
    event.preventDefault();
    const spot = spotOf(card.dataset.node);
    const next = { x: clamp(spot.x + delta[0], WIDTH - CARD_WIDTH), y: clamp(spot.y + delta[1], HEIGHT - CARD_HEIGHT) };
    canvas.nodes[card.dataset.node] = next;
    place(card, next);
    redraw();
    persist();
  });

  // ── Frames ──
  stage.addEventListener('click', (event) => {
    const frame = event.target.closest('[data-frame]');
    if (!frame) return;
    const saved = canvas.frames.find((each) => each.id === frame.dataset.frame);
    if (event.target.closest('[data-dashes]')) {
      saved.dashed = !saved.dashed;
      frame.classList.toggle('is-dashed', saved.dashed);
      persist();
    } else if (event.target.closest('[data-removes]')) {
      canvas.frames = canvas.frames.filter((each) => each !== saved);
      frame.remove();
      persist();
    }
  });

  // ── Lines: a click removes one, or detaches a pole from its parent ──
  lines.addEventListener('click', (event) => {
    const edge = event.target.closest('[data-edge]');
    if (!edge) return;
    if (!edge.dataset.link) {
      moved(() => moveHierarchy(server, poles, edge.dataset.to, null));
      return;
    }
    canvas.links = canvas.links.filter((link) => link.id !== edge.dataset.link);
    edge.remove();
    persist();
  });

  // ── Creating a pole or a frame ──
  const create = board.querySelector('[data-create]');
  const name = create.elements.name;
  let creating = null;
  function openCreate(kind, parent = null) {
    creating = { kind, parent };
    create.hidden = false;
    name.value = '';
    name.placeholder = kind === 'frame' ? texts.frameText : texts.nameText;
    name.setAttribute('aria-label', name.placeholder);
    name.focus();
  }
  board.addEventListener('click', (event) => {
    const asked = event.target.closest('[data-creates]');
    const under = event.target.closest('[data-adds-under]');
    if (asked) openCreate(asked.dataset.creates);
    else if (under) openCreate('pole', under.closest('[data-node]').dataset.node);
    else if (event.target.closest('[data-create] [data-cancels]')) create.hidden = true;
  });
  create.addEventListener('submit', async (event) => {
    event.preventDefault();
    const written = name.value.trim();
    if (!creating || !written) return;
    if (creating.kind === 'frame') {
      const count = canvas.frames.length;
      canvas.frames.push({ id: crypto.randomUUID(), label: written, x: 30 + count * 20, y: 30 + count * 20, w: 420, h: 220, color: null, dashed: false });
      clearTimeout(timer);
      try {
        await send('PUT', `${server}/org-canvas`, { canvas });
      } catch {
        notices.error(texts.saveFailedText);
      }
      location.reload();
      return;
    }
    const body = { name: written, description: null, color: '#6366f1', icon: null, discordRoleId: null, responsableUserId: null, parentHierarchyId: creating.parent };
    moved(async () => {
      await send('POST', `${server}/hierarchies`, body);
      return true;
    });
  });

  // ── Linking two poles ──
  const linkButton = board.querySelector('[data-links]');
  const styles = board.querySelector('[data-styles]');
  let linking = false;
  let from = null;
  let picked = null;
  function showLinking() {
    linkButton.classList.toggle('btn-primary', linking);
    linkButton.classList.toggle('btn-secondary', !linking);
    linkButton.querySelector('[data-on]').hidden = !linking;
    linkButton.querySelector('[data-off]').hidden = linking;
    stage.classList.toggle('is-linking', linking);
    for (const card of stage.querySelectorAll('[data-node]')) card.classList.toggle('is-picked', card.dataset.node === from);
    status.textContent = linking && !picked ? (from ? texts.toText : texts.fromText) : '';
    styles.hidden = !picked;
  }
  function toggleLinking() {
    linking = !linking;
    from = null;
    picked = null;
    showLinking();
  }
  function pick(id) {
    if (!from) from = id;
    else if (from === id) from = null;
    else picked = { from, to: id };
    showLinking();
  }
  linkButton.addEventListener('click', toggleLinking);
  styles.addEventListener('click', (event) => {
    if (event.target.closest('[data-cancels]')) return toggleLinking();
    const choice = event.target.closest('[data-style-choice]')?.dataset.styleChoice;
    if (!choice) return;
    const link = picked;
    toggleLinking();
    if (choice === 'parent') {
      if (!canAttach(poles, link.to, link.from)) return notices.error(texts.failedText);
      moved(() => moveHierarchy(server, poles, link.to, link.from));
      return;
    }
    const id = crypto.randomUUID();
    canvas.links.push({ id, from: link.from, to: link.to, style: choice, linked: false });
    const group = document.createElementNS(SVG, 'g');
    Object.assign(group.dataset, { edge: id, from: link.from, to: link.to, link: id });
    for (const hit of [false, true]) {
      const line = document.createElementNS(SVG, 'path');
      line.setAttribute('fill', 'none');
      if (hit) {
        line.setAttribute('class', 'org-board__hit');
        line.setAttribute('stroke', 'transparent');
        line.setAttribute('stroke-width', '14');
      } else {
        line.setAttribute('stroke', choice === 'dashed' ? 'var(--on-surface-variant)' : '#c9a227');
        line.setAttribute('stroke-width', '2');
        line.setAttribute('stroke-linejoin', 'round');
        if (choice === 'dashed') line.setAttribute('stroke-dasharray', '6 6');
      }
      group.append(line);
    }
    lines.append(group);
    redraw();
    persist();
  });
}
