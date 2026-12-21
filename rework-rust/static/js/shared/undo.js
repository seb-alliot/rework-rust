// A write that waits a moment, during which it can be cancelled: its effect shows
// at once, a banner counts down. Only one waits: the one before goes out first.
// The banner, `.undo`, is a popover: what asks if one is open leaves it out. It is
// dressed by `components/feedback/undo.css`; `data-undo-label` on
// the body names its button.
const USUAL_SECONDS = 3;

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
