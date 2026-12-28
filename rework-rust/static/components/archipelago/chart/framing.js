// An image that fills its frame, enlarged then moved without ever leaving it. All is in
// fractions of the frame, right whatever the size of the window.
export const ZOOM_MIN = 1;
export const ZOOM_MAX = 5;
/** Under it, the whole map is as fine as a detail. */
const DETAIL_FROM = 2;
/** The detail goes past the view: a small move asks for no other. */
const DETAIL_OVERSCAN = 1.3;
/** Enlarged past it, a detail is blurred again. */
const DETAIL_STRETCH = 1.3;

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));

/** Moves the map; its edges stop at those of the frame. */
export const pan = ({ zoom, x, y }, dx, dy) => ({ zoom, x: clamp(x + dx, 1 - zoom, 0), y: clamp(y + dy, 1 - zoom, 0) });

/** Enlarges around a point of the frame, which stays under the pointer. */
export function zoomAt(view, factor, point) {
  const zoom = clamp(view.zoom * factor, ZOOM_MIN, ZOOM_MAX);
  const ratio = zoom / view.zoom;
  return pan({ zoom, x: point.x - (point.x - view.x) * ratio, y: point.y - (point.y - view.y) * ratio }, 0, 0);
}

/** The part of the map to draw finely for this view, or `null` when the ground is enough. */
export function detailArea(view) {
  if (view.zoom < DETAIL_FROM) return null;
  const zoom = Math.max(ZOOM_MIN, view.zoom / DETAIL_OVERSCAN);
  const start = (offset) => clamp((0.5 - offset) / view.zoom - 0.5 / zoom, 0, 1 - 1 / zoom);
  return { x: start(view.x), y: start(view.y), zoom };
}

/** Is this detail still enough for the view? */
export function coversView(area, view) {
  if (view.zoom > area.zoom * DETAIL_OVERSCAN * DETAIL_STRETCH) return false;
  const holds = (start, offset) => -offset / view.zoom >= start - 1e-6 && (1 - offset) / view.zoom <= start + 1 / area.zoom + 1e-6;
  return holds(area.x, view.x) && holds(area.y, view.y);
}
