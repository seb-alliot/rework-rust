// `components/sanctions/evidence_viewer.html`: the link to share, and the picture that is
// enlarged, dragged and turned.
//   <a href="…" data-opens-evidence="{file}">  shows the file over the page, which holds an
//                                              `asked_dialog`; a page of its own otherwise
const MOST = 6;
const STEP = 1.4;
/** What a click enlarges to. */
const CLICKED = 2.5;
/** Further than this, a press is a drag. */
const STILL = 8;
const COPIED_FOR = 2000;

/** Keeps the picture on its stage: it can't be lost out of sight. */
function kept({ s, x, y }, image, stage) {
  const most = { x: Math.max(0, (image.width * s - stage.width) / 2), y: Math.max(0, (image.height * s - stage.height) / 2) };
  return { s, x: Math.min(most.x, Math.max(-most.x, x)), y: Math.min(most.y, Math.max(-most.y, y)) };
}

/** Enlarges towards a point, from the middle of the stage, which stays under the pointer. */
function enlarged(view, wanted, px, py, image, stage) {
  const s = Math.min(MOST, Math.max(1, wanted));
  const ratio = s / view.s;
  return kept({ s, x: px - (px - view.x) * ratio, y: py - (py - view.y) * ratio }, image, stage);
}

function start(part) {
  const stage = part.querySelector('[data-stage]');
  const image = stage.querySelector('img');
  const bar = part.querySelector('[role="toolbar"]');
  const button = (does) => bar.querySelector(`[data-does="${does}"]`);
  const pointers = new Map();
  let view = { s: 1, x: 0, y: 0 };
  let turns = 0;
  let room = { width: 0, height: 0 };
  // Its size as shown before it is enlarged and turned.
  let shown = { width: 0, height: 0 };
  let pinch = 0;
  let travelled = 0;
  let isImagePressed = false;

  const isSideways = () => turns % 2 !== 0;
  // On its side, the picture may be larger than the stage: it is made smaller.
  const fit = () => (isSideways() && shown.width && shown.height ? Math.min(1, room.width / shown.height, room.height / shown.width) : 1);
  const box = () => (isSideways() ? { width: shown.height * fit(), height: shown.width * fit() } : shown);

  function draw(next = view) {
    view = next;
    image.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.s * fit()}) rotate(${turns * 90}deg)`;
    image.classList.toggle('is-enlarged', view.s > 1);
    image.classList.toggle('is-moving', pointers.size > 0);
    button('out').disabled = view.s <= 1;
    button('in').disabled = view.s >= MOST;
    button('fit').textContent = `${image.naturalWidth ? Math.round((shown.width * fit() * view.s * 100) / image.naturalWidth) : 100} %`;
  }

  function measure() {
    room = { width: stage.clientWidth, height: stage.clientHeight };
    shown = { width: image.offsetWidth, height: image.offsetHeight };
    draw(kept(view, box(), room));
  }
  function zoomAt(wanted, clientX, clientY) {
    const around = stage.getBoundingClientRect();
    draw(enlarged(view, wanted, clientX - around.left - around.width / 2, clientY - around.top - around.height / 2, box(), around));
  }
  const does = {
    out: () => draw(enlarged(view, view.s / STEP, 0, 0, box(), room)),
    in: () => draw(enlarged(view, view.s * STEP, 0, 0, box(), room)),
    fit: () => draw({ s: 1, x: 0, y: 0 }),
    turn: () => { turns -= 1; does.fit(); },
  };

  function fail() {
    image.hidden = true;
    stage.querySelector('p').hidden = false;
    bar.hidden = true;
  }
  image.addEventListener('load', measure);
  image.addEventListener('error', fail);
  if (image.complete) (image.naturalWidth ? measure : fail)();
  bar.addEventListener('click', ({ target }) => does[target.closest('button')?.dataset.does]?.());

  const spread = () => {
    const [a, b] = [...pointers.values()];
    return { length: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };
  stage.addEventListener('pointerdown', (event) => {
    // The stage hears of the release: what was really pressed is kept.
    if (pointers.size === 0) {
      isImagePressed = event.target === image;
      travelled = 0;
    }
    stage.setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pointers.size === 2) {
      pinch = spread().length;
      // Two fingers are never a click.
      travelled = Infinity;
    }
    draw();
  });
  stage.addEventListener('pointermove', (event) => {
    const before = pointers.get(event.pointerId);
    if (!before) return;
    const dx = event.clientX - before.x;
    const dy = event.clientY - before.y;
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    travelled += Math.abs(dx) + Math.abs(dy);
    if (pointers.size === 2) {
      const now = spread();
      if (pinch) zoomAt(view.s * (now.length / pinch), now.x, now.y);
      pinch = now.length;
    } else if (view.s > 1) {
      draw(kept({ s: view.s, x: view.x + dx, y: view.y + dy }, box(), room));
    }
  });
  function release(event) {
    if (!pointers.delete(event.pointerId)) return;
    pinch = 0;
    draw();
    if (event.type !== 'pointerup' || pointers.size || !isImagePressed || travelled > STILL) return;
    if (view.s > 1) does.fit();
    else zoomAt(CLICKED, event.clientX, event.clientY);
  }
  stage.addEventListener('pointerup', release);
  stage.addEventListener('pointercancel', release);
  // Not passive: the browser would scroll or enlarge the page.
  stage.addEventListener('wheel', (event) => {
    event.preventDefault();
    zoomAt(view.s * Math.exp(-event.deltaY * 0.0015), event.clientX, event.clientY);
  }, { passive: false });

  // Until the picture is gone, with the dialog that showed it.
  const watch = new AbortController();
  const whileThere = (act) => (event) => (part.isConnected ? act(event) : watch.abort());
  window.addEventListener('resize', whileThere(measure), { signal: watch.signal });
  window.addEventListener('keydown', whileThere((event) => {
    if (event.ctrlKey || event.metaKey || event.altKey || bar.hidden) return;
    ({ '+': does.in, '=': does.in, '-': does.out, 0: does.fit, r: does.turn, R: does.turn })[event.key]?.();
  }), { signal: watch.signal });
}

document.addEventListener('click', (event) => {
  const link = event.target.closest('[data-opens-evidence]');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  window.htmx.ajax('GET', `/sanction-evidence/${encodeURIComponent(link.dataset.opensEvidence)}`, { source: link, target: '#asked-dialog', swap: 'innerHTML' });
});

document.addEventListener('click', async ({ target }) => {
  if (target.closest('[data-closes-tab]')) window.close();
  const button = target.closest('[data-shares-evidence]');
  const said = button?.querySelector('[data-copied]');
  if (!button || button.hasAttribute('data-is-copied')) return;
  await navigator.clipboard.writeText(button.dataset.sharesEvidence);
  const usual = said.textContent;
  const show = (isCopied) => {
    button.toggleAttribute('data-is-copied', isCopied);
    said.textContent = isCopied ? said.dataset.copied : usual;
    button.querySelector('[data-usual]').hidden = isCopied;
    button.querySelector('[data-done]').hidden = !isCopied;
  };
  show(true);
  setTimeout(show, COPIED_FOR, false);
});

document.querySelectorAll('[data-evidence-image]').forEach(start);
// Asked for in a dialog.
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll('[data-evidence-image]').forEach(start));
