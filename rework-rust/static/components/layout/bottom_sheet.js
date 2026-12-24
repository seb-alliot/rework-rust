// `components/layout/bottom_sheet.html`: on a phone, a popover `data-bottom-sheet` is a
// sheet, `BottomSheet.svelte` of `@kotbo/ui`. It goes from one stop to another by its head,
// and closes when it is pulled down from anywhere, as long as nothing under the finger is
// scrolled.
import { clearSize, magnet, sizeSheet } from 'kotbo/sheet-magnet';

const phone = matchMedia('(max-width: 767px)');
const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** What ends the listeners of each open sheet. */
const opened = new WeakMap();
/** How those that htmx is about to draw again are. */
const kept = new Map();

const bodyOf = (sheet) => sheet.querySelector('.bottom-sheet__body');

/** A long pull, or a short sharp one. */
const isPulledEnough = (distance, elapsed) => distance > 90 || (distance > 30 && distance / Math.max(elapsed, 1) > 0.6);

function isFree(sheet, target) {
  if (target.closest(':popover-open, dialog[open]') !== sheet) return false;
  if (target.closest('input, textarea, select, [contenteditable="true"], [data-grab]')) return false;
  for (let node = target; node && node !== sheet; node = node.parentElement) if (node.scrollTop > 0) return false;
  return true;
}

function open(sheet) {
  const until = new AbortController();
  const { signal } = until;
  opened.get(sheet)?.abort();
  opened.set(sheet, until);

  const before = kept.get(sheet.id);
  sheet.classList.toggle('is-still', Boolean(before));
  if (!sheet.hasAttribute('tabindex')) sheet.tabIndex = -1;

  let detent = before?.detent ?? sheet.dataset.bottomSheet;
  let height = null;
  let offset = 0;
  let isPulled = false;

  function apply() {
    sizeSheet(sheet, detent, height);
    if (offset > 0) sheet.style.transform = `translate3d(0, ${offset}px, 0)`;
    if (isPulled) sheet.style.transition = 'none';
    sheet.dataset.detent = detent;
  }
  const close = () => sheet.hidePopover();

  magnet(sheet, {
    detent: () => detent,
    drag: (dragged) => {
      height = dragged;
      apply();
    },
    release: (next) => {
      if (next === 'closed') return close();
      detent = next;
      apply();
    },
  }, { signal });

  function release(elapsed) {
    isPulled = false;
    if (isPulledEnough(offset, elapsed)) return close();
    offset = 0;
    apply();
  }

  let start = null;
  sheet.addEventListener('touchstart', ({ touches, target, timeStamp }) => {
    start = touches.length === 1 && isFree(sheet, target) ? { x: touches[0].clientX, y: touches[0].clientY, at: timeStamp } : null;
  }, { passive: true, signal });
  sheet.addEventListener('touchmove', (event) => {
    if (!start) return;
    const dx = event.touches[0].clientX - start.x;
    const dy = event.touches[0].clientY - start.y;
    if (!isPulled && (dy <= 0 || Math.abs(dx) > dy)) {
      if (Math.hypot(dx, dy) > 6) start = null;
      return;
    }
    isPulled = true;
    if (event.cancelable) event.preventDefault();
    offset = Math.max(0, dy);
    apply();
  }, { passive: false, signal });
  for (const type of ['touchend', 'touchcancel']) {
    sheet.addEventListener(type, ({ timeStamp }) => {
      if (start && isPulled) release(timeStamp - start.at);
      start = null;
    }, { signal });
  }

  // With a mouse, it scrolls what it holds too.
  sheet.addEventListener('pointerdown', (event) => {
    if (event.pointerType !== 'mouse' || event.button !== 0 || !isFree(sheet, event.target)) return;
    const over = new AbortController();
    let isMoved = false;
    const finish = (elapsed) => {
      over.abort();
      if (isMoved) release(elapsed);
    };
    addEventListener('pointermove', (move) => {
      const dy = move.clientY - event.clientY;
      if (!isMoved && Math.hypot(move.clientX - event.clientX, dy) < 7) return;
      isMoved = true;
      isPulled = dy > 0;
      offset = Math.max(0, dy);
      const body = bodyOf(sheet);
      if (body) body.scrollTop = -dy;
      apply();
    }, { signal: over.signal });
    addEventListener('pointerup', (up) => {
      // The click after a drag does nothing.
      if (isMoved) {
        const swallow = (click) => {
          click.preventDefault();
          click.stopPropagation();
        };
        addEventListener('click', swallow, { capture: true, once: true });
        setTimeout(() => removeEventListener('click', swallow, true));
      }
      finish(up.timeStamp - event.timeStamp);
    }, { signal: over.signal });
    addEventListener('pointercancel', () => finish(Infinity), { signal: over.signal });
  }, { signal });

  sheet.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-resizes-sheet]')) return;
    detent = detent === 'full' ? 'half' : 'full';
    apply();
  }, { signal });
  // Half way up, a field would be under the keyboard.
  sheet.addEventListener('focusin', ({ target }) => {
    if (!target.matches('input, textarea')) return;
    detent = 'full';
    apply();
  }, { signal });
  sheet.addEventListener('keydown', (event) => {
    if (event.key !== 'Tab') return;
    const fields = [...sheet.querySelectorAll(FOCUSABLE)].filter((field) => field.checkVisibility());
    if (!fields.length) return event.preventDefault();
    const [first, last] = [fields[0], fields.at(-1)];
    const { activeElement } = document;
    if (event.shiftKey ? activeElement === first || activeElement === sheet : activeElement === last) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    }
  }, { signal });
  apply();
}

function forget(sheet) {
  opened.get(sheet)?.abort();
  opened.delete(sheet);
  clearSize(sheet);
  delete sheet.dataset.detent;
}

// Neither of them bubbles.
document.addEventListener('beforetoggle', ({ target, newState }) => {
  if (!target.matches?.('[data-bottom-sheet]')) return;
  if (newState === 'open' && phone.matches) open(target);
  else if (newState !== 'open') forget(target);
}, { capture: true });
document.addEventListener('toggle', ({ target, newState }) => {
  if (newState !== 'open' || !opened.has(target)) return;
  const before = kept.get(target.id);
  if (before) bodyOf(target)?.scrollTo(0, before.scroll);
  if (!target.contains(document.activeElement)) target.focus({ preventScroll: true });
}, { capture: true });

// A sheet `manual` stays under the dialog it opens: the browser doesn't close it alone.
const manual = () => (document.querySelector('dialog[open]') ? null : [...document.querySelectorAll('[data-bottom-sheet][popover="manual"]:popover-open')].at(-1));
document.addEventListener('click', ({ target }) => {
  if (target === document.documentElement) manual()?.hidePopover();
});
document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || event.defaultPrevented || document.querySelector('[popover="auto"]:popover-open, [popover=""]:popover-open')) return;
  manual()?.hidePopover();
});

document.addEventListener('htmx:beforeSwap', ({ detail: { target } }) => {
  for (const sheet of document.querySelectorAll('[data-bottom-sheet]:popover-open')) {
    if (target.contains(sheet) && sheet.dataset.detent) kept.set(sheet.id, { detent: sheet.dataset.detent, scroll: bodyOf(sheet)?.scrollTop ?? 0 });
  }
});
// Once those of the page were opened again: `toggle` comes after.
document.addEventListener('kotbo:added', () => setTimeout(() => kept.clear(), 50));

phone.addEventListener('change', () => {
  for (const sheet of document.querySelectorAll('[data-bottom-sheet]:popover-open')) sheet.hidePopover();
});
