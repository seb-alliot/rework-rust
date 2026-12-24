// The stops of a sheet on a phone, `sheetMagnet.ts` of `@kotbo/ui`: it follows the finger,
// or the mouse by its head (`data-grab`), then goes to the nearest one: `full`, `half` or
// `closed`. Heights in pixels, speed in pixels by millisecond, downwards.

/** The stop nearest to where the gesture was taking the sheet. */
export function nextDetent(height, velocity, full, half) {
  const goal = height - velocity * 220;
  const stops = [['full', full], ['half', half], ['closed', 0]];
  return stops.reduce((best, stop) => (Math.abs(stop[1] - goal) < Math.abs(best[1] - goal) ? stop : best))[0];
}

/** Whether a gesture moves the sheet, or scrolls what it holds. */
function claims(detent, dx, dy, isByHead, isScrolled) {
  if (Math.abs(dx) > Math.abs(dy)) return false;
  if (isByHead || detent === 'half') return true;
  return dy > 0 && !isScrolled;
}

const sizes = () => ({ full: innerHeight - 40, half: Math.round(innerHeight * 0.58) });

/** Gives `sheet` the height of its stop, or the one it has under the finger. */
export function sizeSheet({ style }, detent, height = null) {
  if (height === null) {
    style.height = detent === 'half' ? '58dvh' : 'calc(100dvh - 2.5rem)';
    style.transform = '';
    style.transition = '';
    return;
  }
  const { half } = sizes();
  style.height = `${Math.max(height, half)}px`;
  style.transform = `translateY(${Math.max(0, half - height)}px)`;
  style.transition = 'none';
}

export function clearSize({ style }) {
  for (const name of ['height', 'transform', 'transition']) style[name] = '';
}

/** `detent()` gives its stop; `drag(height)` follows, `null` at the end; `release(detent)`. */
export function magnet(sheet, { detent, drag, release }, { signal } = {}) {
  let dragged = 0;
  let start = null;

  function begin(x, y, target, at) {
    // What opened over it moves alone.
    if (target.closest(':popover-open, dialog[open]') !== sheet) return;
    if (target.closest('input, textarea, select, [contenteditable="true"], [data-no-swipe]')) return;
    let isScrolled = false;
    for (let up = target; up && up !== sheet; up = up.parentElement) if (up.scrollTop > 0) isScrolled = true;
    start = { x, y, base: sheet.getBoundingClientRect().height, isByHead: Boolean(target.closest('[data-grab]')), isScrolled, isClaimed: false, last: y, at, speed: 0 };
  }

  function follow(x, y, at, event) {
    if (!start) return;
    const dx = x - start.x;
    const dy = y - start.y;
    if (!start.isClaimed) {
      if (Math.hypot(dx, dy) < 6) return;
      if (!claims(detent(), dx, dy, start.isByHead, start.isScrolled)) {
        start = null;
        return;
      }
      start.isClaimed = true;
    }
    if (event.cancelable) event.preventDefault();
    start.speed = (y - start.last) / Math.max(1, at - start.at);
    start.last = y;
    start.at = at;
    const { full } = sizes();
    const height = start.base - dy;
    dragged = height > full ? full + (height - full) / 5 : Math.max(0, height);
    drag(dragged);
  }

  function end(at) {
    if (start?.isClaimed) {
      const { full, half } = sizes();
      drag(null);
      release(nextDetent(dragged, at - start.at > 90 ? 0 : start.speed, full, half));
    }
    start = null;
  }

  /** The click after a drag does nothing. */
  const swallow = (event) => {
    event.preventDefault();
    event.stopPropagation();
  };

  sheet.addEventListener('touchstart', ({ touches, target, timeStamp }) => {
    if (touches.length === 1) begin(touches[0].clientX, touches[0].clientY, target, timeStamp);
    else start = null;
  }, { passive: true, signal });
  // Not passive: the browser would keep the gesture to scroll.
  sheet.addEventListener('touchmove', (event) => follow(event.touches[0].clientX, event.touches[0].clientY, event.timeStamp, event), { passive: false, signal });
  for (const type of ['touchend', 'touchcancel']) sheet.addEventListener(type, ({ timeStamp }) => end(timeStamp), { signal });

  sheet.addEventListener('pointerdown', (event) => {
    if (event.pointerType !== 'mouse' || event.button !== 0 || !event.target.closest('[data-grab]')) return;
    begin(event.clientX, event.clientY, event.target, event.timeStamp);
    const until = new AbortController();
    addEventListener('pointermove', (move) => follow(move.clientX, move.clientY, move.timeStamp, move), { signal: until.signal });
    addEventListener('pointerup', (up) => {
      until.abort();
      if (start?.isClaimed) sheet.addEventListener('click', swallow, { capture: true, once: true });
      end(up.timeStamp);
      setTimeout(() => sheet.removeEventListener('click', swallow, { capture: true }));
    }, { signal: until.signal });
  }, { signal });
}
