// The page of the menus the pointer rests on, asked for before the click: `show_part.js`
// then has it already, or nearly. Its files go to the cache of the browser, and none runs.
import { filesToCome } from 'kotbo/page-files';

const LINKS = '[data-follows-page]:not([data-live-part]) a[href]';
/** A pointer that only crosses the menu asks for nothing. */
const REST = 80;
/** Beyond, what the page says may have changed. */
const FRESH = 5000;

/** The one page kept: `{ address, page, at, stop }`. */
let kept = null;

function forget() {
  kept?.stop.abort();
  kept = null;
}

/** The page asked for at `address`, `null` when there is none, it is too old or it was
 * refused. It is given once: showing a page takes it apart. */
export async function takeAhead(address, signal) {
  if (kept?.address !== address || performance.now() - kept.at > FRESH) {
    forget();
    return null;
  }
  const { page, stop } = kept;
  kept = null;
  signal.addEventListener('abort', () => stop.abort(), { once: true });
  return page;
}

/** `read(url, signal)` gives the page of a `url` that `mayOpen`. */
export function readAhead(mayOpen, read) {
  if (navigator.connection?.saveData) return;

  function ask(link) {
    const url = new URL(link.href);
    if (!link.isConnected || !mayOpen(url) || url.href === location.href) return;
    if (kept?.address === url.href && performance.now() - kept.at <= FRESH) return;
    forget();
    const stop = new AbortController();
    const page = read(url, stop.signal).then((found) => {
      for (const file of filesToCome(found)) fetch(file, { priority: 'low' }).then((answer) => answer.blob()).catch(() => {});
      return found;
    }).catch(() => null);
    kept = { address: url.href, page, at: performance.now(), stop };
  }

  let resting;
  document.addEventListener('pointerover', ({ target, pointerType }) => {
    clearTimeout(resting);
    const link = target.closest?.(LINKS);
    // Away from its link, something may be written that changes what the page says.
    if (kept && link?.href !== kept.address) forget();
    if (link && pointerType === 'mouse') resting = setTimeout(ask, REST, link);
  });
  // A finger doesn't rest: the page is asked for as it touches the screen.
  document.addEventListener('pointerdown', ({ target, button }) => {
    const link = button === 0 && target.closest?.(LINKS);
    if (link) ask(link);
  });
}
