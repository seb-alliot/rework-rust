// A write that waits a moment, during which it can be cancelled: its effect shows
// at once, a banner counts down. Only one waits: the one before goes out first.
// The banner, `.undo`, is a popover: what asks if one is open leaves it out. It is
// dressed by `components/feedback/undo.css`; `data-undo-label` on
// the body names its button.
const USUAL_SECONDS = 3;
/** How far down the banner is pulled before it follows, then before it is put away. */
const PULL = 8;
const PUT_AWAY = 36;

let waiting;
let timer;

const zone = Object.assign(document.createElement('div'), { className: 'undo' });
zone.setAttribute('role', 'status');
zone.popover = 'manual';

/** Above what is open; within the dialog, outside which nothing can be clicked. */
function lift() {
  (document.querySelector('dialog[open]') ?? document.body).append(zone);
  zone.showPopover();
}
// It outlives the dialog it was shown in. `close` doesn't bubble.
document.addEventListener('close', () => { if (waiting) lift(); }, { capture: true });

function take() {
  const action = waiting;
  waiting = undefined;
  clearTimeout(timer);
  zone.replaceChildren();
  if (zone.matches(':popover-open')) zone.hidePopover();
  return action;
}

/** Sends what waits, now. */
async function flush() {
  const action = take();
  if (!action) return;
  try {
    await action.commit();
  } catch {
    action.revert();
  }
}

/** A banner pulled down is put away: what waits is sent at once. */
function pullsDown(banner) {
  let from;
  let pulled = 0;
  const stop = () => {
    from = undefined;
    pulled = 0;
    banner.style.removeProperty('translate');
  };
  banner.addEventListener('pointerdown', ({ button, clientY }) => { from = button === 0 ? clientY : undefined; });
  banner.addEventListener('pointermove', ({ clientY, pointerId }) => {
    if (from === undefined) return;
    pulled = clientY - from > PULL ? clientY - from : 0;
    // Not before: a press on its button is still a click.
    if (pulled) banner.setPointerCapture(pointerId);
    banner.style.setProperty('translate', `0 ${pulled}px`);
  });
  banner.addEventListener('pointerup', () => {
    if (pulled > PUT_AWAY) flush();
    stop();
  });
  banner.addEventListener('pointercancel', stop);
}

export const isWaiting = () => Boolean(waiting);

/** `commit` writes, `apply` and `revert` show and hide its effect. */
export function runLater({ text, seconds = USUAL_SECONDS, apply, commit, revert }) {
  flush();
  apply?.();
  waiting = { commit, revert: () => revert?.() };
  const button = Object.assign(document.createElement('button'), { type: 'button', className: 'btn btn-secondary btn-sm', textContent: document.body.dataset.undoLabel });
  const said = Object.assign(document.createElement('span'), { textContent: text });
  const banner = Object.assign(document.createElement('div'), { className: 'undo__banner' });
  banner.style.setProperty('--seconds', `${seconds}s`);
  banner.append(said, button);
  pullsDown(banner);
  zone.replaceChildren(banner);
  lift();

  let left = seconds * 1000;
  let since;
  const start = () => {
    since = Date.now();
    banner.classList.remove('is-held');
    clearTimeout(timer);
    timer = setTimeout(flush, left);
  };
  button.addEventListener('click', () => take()?.revert());
  // Time enough for who reaches the button with the keyboard.
  button.addEventListener('focus', () => {
    if (!button.matches(':focus-visible')) return;
    clearTimeout(timer);
    left -= Date.now() - since;
    banner.classList.add('is-held');
  });
  button.addEventListener('blur', () => { if (waiting && banner.isConnected && banner.classList.contains('is-held')) start(); });
  start();
}

addEventListener('beforeunload', flush);
document.addEventListener('kotbo:leaves', flush);
