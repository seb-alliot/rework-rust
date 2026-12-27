// The bubble of the planning: an item in short, or the few fields of a new one,
// beside what it is about. The server draws it alone when its address has `part`.
import { onPage } from 'kotbo/page';
import { openPage } from 'kotbo/show';
import { applyComputedStyles } from 'kotbo/styles';
import { draftOf, fillDraft, prepareForms, saveDraft, withDates } from 'kotbo/planning-forms';

const GAP = 8;

/** Those of the page shown. */
let bubble;
// A dialog shown from the bubble closes it, and would go away inside it.
let dialogs;

/** A button of `part` whose click still waits (`data-undo`) has to outlive it. */
export function keepWaiting(part) {
  document.getElementById('plan-deeds').append(...part.querySelectorAll('[data-undo][aria-busy]'));
}

let turn = 0;
let whenClosed;
/** The address of what it shows. */
let shown;

/** What the server draws at `address`, or nothing once the page moves there. */
async function partOf(address) {
  const asked = ++turn;
  const url = new URL(address, location.href);
  url.searchParams.set('part', '1');
  const response = await fetch(url).catch(() => null);
  const html = response?.ok && !response.redirected ? await response.text() : '';
  if (asked !== turn) return undefined;
  const { body } = new DOMParser().parseFromString(html, 'text/html');
  if (!body.children.length) {
    openPage(address);
    return undefined;
  }
  keepWaiting(dialogs);
  dialogs.replaceChildren(...body.querySelectorAll('dialog'));
  dialogs.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  return body;
}

async function fill(address, draft = {}) {
  const part = await partOf(address);
  if (!part) return false;
  keepWaiting(bubble);
  bubble.replaceChildren(...part.childNodes);
  bubble.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  applyComputedStyles(bubble);
  prepareForms(bubble);
  fillDraft(bubble, draft);
  return true;
}

/** On the side of `anchor` with room for it, within the window. */
function placeBy(anchor) {
  const from = anchor.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = bubble;
  const right = from.right + GAP;
  const left = right + width + GAP <= innerWidth ? right : from.left - GAP - width;
  bubble.style.setProperty('left', `${Math.max(GAP, Math.min(left, innerWidth - width - GAP))}px`);
  bubble.style.setProperty('top', `${Math.max(GAP, Math.min(from.top, innerHeight - height - GAP))}px`);
}

/** Opens `address` beside `anchor`; `closed` is called once it closes. */
export async function openBubble(address, anchor, closed) {
  closeBubble();
  anchor.setAttribute('aria-busy', 'true');
  const isFilled = await fill(address);
  anchor.removeAttribute('aria-busy');
  if (!isFilled) {
    closed?.();
    return;
  }
  whenClosed = closed;
  shown = address;
  bubble.showPopover();
  if (anchor.isConnected) placeBy(anchor);
  (bubble.querySelector('form :is(input, select):not([type="hidden"])') ?? bubble).focus({ preventScroll: true });
}

const closeBubble = () => { if (bubble.matches(':popover-open')) bubble.hidePopover(); };

/** Once what it held is written. */
export function closeWritten() {
  closeBubble();
  for (const dialog of dialogs.querySelectorAll('dialog[open]')) dialog.close();
}

/** Shows the same item as it is now; `stays` names the button that changed it. */
export async function fillAgain(stays) {
  if (!bubble.matches(':popover-open') || !await fill(shown)) return;
  bubble.querySelector(`[data-stays="${stays}"]`)?.focus({ preventScroll: true });
}

/** Asks what goes with the meeting `address` shows, before it is deleted. */
export async function askRemoval(address) {
  if (await partOf(address)) dialogs.querySelector('dialog')?.showModal();
}

onPage('#plan-bubble', (part, signal) => {
  bubble = part;
  dialogs = document.getElementById('plan-bubble-dialogs');
  bubble.tabIndex = -1;
  bubble.addEventListener('toggle', ({ newState }) => {
    if (newState !== 'closed') return;
    whenClosed?.();
    whenClosed = undefined;
  });

  bubble.addEventListener('click', async (event) => {
    const link = event.target.closest('a');
    if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (link.matches('[data-whole]')) {
      event.preventDefault();
      saveDraft(draftOf(bubble));
      openPage(withDates(link.href, bubble));
    } else if (link.closest('.tabs')) {
      event.preventDefault();
      const isShown = await fill(withDates(link.href, bubble), draftOf(bubble));
      if (isShown) bubble.querySelector('.tabs [aria-current]')?.focus({ preventScroll: true });
    }
  });
  signal.addEventListener('abort', () => {
    turn += 1;
    whenClosed = undefined;
  }, { once: true });
});
