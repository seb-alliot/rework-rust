// The page of the menus the pointer rests on, asked for before the click: `show_part.js`
// then has it already, or nearly. Its files go to the cache of the browser, and none runs.
import { filesToCome } from 'kotbo/page-files';

const LINKS = '[data-follows-page]:not([data-live-part]) a[href]';
/** A pointer that only crosses the menu asks for nothing. */
const REST = 80;
/** Beyond, what the page says may have changed. */
const FRESH = 5000;

/** The one page kept: `{ address, page, at }`. A page forgotten is still read to its end:
 * the server makes who asks Discord wait after a question left without its answer. */
let kept = null;

/** The page asked for at `address`, `null` when there is none, it is too old or it was
 * refused. It is given once: showing a page takes it apart. */
export function takeAhead(address) {
  const found = kept?.address === address && performance.now() - kept.at <= FRESH ? kept.page : null;
  kept = null;
  return found;
}

/** `read(url)` gives the page of a `url` that `mayOpen`. */
export function readAhead(mayOpen, read) {
  if (navigator.connection?.saveData) return;

  function ask(link) {
    const url = new URL(link.href);
    if (!link.isConnected || !mayOpen(url) || url.href === location.href) return;
    if (kept?.address === url.href && performance.now() - kept.at <= FRESH) return;
    const page = read(url).then((found) => {
      for (const file of filesToCome(found)) fetch(file, { priority: 'low' }).then((answer) => answer.blob()).catch(() => {});
      return found;
    }).catch(() => null);
    kept = { address: url.href, page, at: performance.now() };
  }

  let resting;
  document.addEventListener('pointerover', ({ target, pointerType }) => {
    clearTimeout(resting);
    const link = target.closest?.(LINKS);
    // Away from its link, something may be written that changes what the page says.
    if (link?.href !== kept?.address) kept = null;
    if (link && pointerType === 'mouse') resting = setTimeout(ask, REST, link);
  });
  // A finger doesn't rest: the page is asked for as it touches the screen.
  document.addEventListener('pointerdown', ({ target, button }) => {
    const link = button === 0 && target.closest?.(LINKS);
    if (link) ask(link);
  });
}
