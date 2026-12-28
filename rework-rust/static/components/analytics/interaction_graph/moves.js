// The graph moved by dragging, with the mouse or a finger, and zoomed with the wheel.

/** `state`: its `zoom`, `panX` and `panY`, which `place` shows. */
export function followMoves({ root, canvas, state, place }) {
  // The window outlives the graph, which htmx may replace.
  const onceGone = new AbortController();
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
}
