// The hours of a day on the grids of the planning: which one is under the pointer, and
// what is drawn from one to another. A track is a `[data-track]` of `drag.js`.
const MINUTE = 60_000;
export const DAY = 24 * 60;
/** What a move and a length count in. */
export const STEP = 15;
/** What drawing counts in. */
export const SLOT = 30;

export const clamp = (value, least, most) => Math.min(most, Math.max(least, value));
export const stepped = (minutes) => Math.round(minutes / STEP) * STEP;

/** `2026-12-21T18:30`, `minutes` after the midnight of `day` or after a time. */
export const writtenAt = (from, minutes) =>
  new Date(Date.parse(`${from.length > 10 ? from : `${from}T00:00`}Z`) + minutes * MINUTE).toISOString().slice(0, 16);
export const minutesOf = (written) => Number(written.slice(11, 13)) * 60 + Number(written.slice(14, 16));
export const daysBetween = (from, to) => (Date.parse(to) - Date.parse(from)) / (DAY * MINUTE);

export const spanOf = ({ dataset }) => ({ first: Number(dataset.first ?? 0), last: Number(dataset.last ?? DAY) });

export function minutesAt(track, { clientX, clientY }) {
  const box = track.getBoundingClientRect();
  const { first, last } = spanOf(track);
  const part = track.dataset.track === 'down' ? (clientY - box.top) / box.height : (clientX - box.left) / box.width;
  return first + clamp(part, 0, 1) * (last - first);
}

/** The half hour of `track` under the pointer. */
export function slotAt(track, event) {
  const { first, last } = spanOf(track);
  return clamp(Math.floor(minutesAt(track, event) / SLOT) * SLOT, first, last - SLOT);
}

/** Draws `from` to `until` on `track`. */
export function drawGhost(track, from, until, note = '') {
  const { first, last } = spanOf(track);
  const ghost = track.querySelector('.plan-ghost') ?? track.appendChild(Object.assign(document.createElement('div'), { className: 'plan-ghost' }));
  const part = (minutes) => `${(clamp(minutes, 0, last - first) / (last - first)) * 100}%`;
  ghost.style.setProperty('--at', part(from - first));
  ghost.style.setProperty('--length', part(until - from));
  const said = `${writtenAt('2000-01-01', from).slice(11)} – ${writtenAt('2000-01-01', until).slice(11)}`;
  ghost.replaceChildren(Object.assign(document.createElement('b'), { textContent: said }), ...(note ? [Object.assign(document.createElement('small'), { textContent: note })] : []));
  return ghost;
}
