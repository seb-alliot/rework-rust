// The one way to show something else without the browser loading a page: a part of the
// page, or a whole page in the place of this one. Whoever asked, a link, a form of htmx,
// a script or the server, what is put there is made ready by `dress`.
//   data-in-place='["/", "/modules", "/members/*/case"]'   on the body: the pages opened
//                          so, `*` for a part that changes; written by the server
//                          (`dashboard_frame/layout/in_place_pages.rs`, or
//                          `layouts/member.html`). To and from the others, the browser
//                          loads the page
//   data-page-root="/admin"   on the body too: what these addresses follow, `/` for
//                          nothing. Two pages with the same one have the same frame
//   data-follows-page="…"  a part of the frame that depends on the page: drawn again
//                          with it
import { guardNew } from 'kotbo/actions';
import { readAhead, takeAhead } from 'kotbo/page-ahead';
import { loadScripts, prepareStyles } from 'kotbo/page-files';
import { leavePage, startPage } from 'kotbo/page';
import { read } from 'kotbo/read';
import { applyComputedStyles } from 'kotbo/styles';

const main = document.getElementById('main-content');
const { pageRoot, inPlace = '[]' } = document.body.dataset;
const ROOT = pageRoot === '/' ? '' : pageRoot;
const PAGES = JSON.parse(inPlace).map((page) => page.split('/'));

/** Makes ready what was just put in the page: its styles, its forms, its fields. */
export function dress(part) {
  applyComputedStyles(part);
  guardNew(part);
  part.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  part.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
}

/** Shows `place`, an element or its selector, as the page at `address` has it. The
 * server is told which one is asked for (`HX-Target`), and reads what it needs only. */
export function showPart(address, place) {
  const part = typeof place === 'string' ? document.querySelector(place) : place;
  return window.htmx.ajax('GET', address, { source: part, target: part, select: `#${CSS.escape(part.id)}`, swap: 'outerHTML show:none' });
}

// ---- a page in the place of this one

/** Whether the browser may be spared the page at `url`. */
export function opensInPlace({ origin, pathname }) {
  if (ROOT === undefined || origin !== location.origin || !`${pathname}/`.startsWith(`${ROOT}/`)) return false;
  const path = pathname.slice(ROOT.length).replace(/\/$/, '') || '/';
  const parts = path.split('/');
  // A file has an extension: the browser saves it.
  return !parts.at(-1).includes('.')
    && PAGES.some((page) => page.length === parts.length && page.every((part, at) => part === '*' || part === parts[at]));
}

const isHere = Boolean(main) && opensInPlace(location);
const withoutHash = ({ pathname, search }) => pathname + search;

/** The page shown: `history` may already be at the next one. */
let shown = location.href;
let entry = 0;
let entries = 0;
const scrolls = new Map();
/** The page being asked for, `null` when there is none. The one another takes the place of
 * is read to its end: the server makes who asks Discord wait after a question left. */
let asking = null;

/** Whether leaving would lose something: only the browser can ask the member. */
export function wouldAsk() {
  const leaving = new Event('beforeunload', { cancelable: true });
  dispatchEvent(leaving);
  return leaving.defaultPrevented;
}

async function readPage(url) {
  const page = await read(url, { as: 'page' });
  if (!page.getElementById('main-content') || page.body.dataset.pageRoot !== pageRoot) throw new Error(`${url.pathname}: not a page of this frame`);
  return page;
}

function closeWhatIsOver() {
  for (const dialog of document.querySelectorAll('dialog[open]')) if (!main.contains(dialog)) dialog.close();
  for (const popover of document.querySelectorAll(':popover-open')) if (popover.popover === 'auto') popover.hidePopover();
}

/** The bar below the pages of a phone: `kotbo.js` keeps its tabs in the member's order. */
function followTabs(page) {
  const [bar, next] = [document, page].map((each) => each.querySelector('[data-kotbo-tabbar]'));
  if (!bar || !next) return;
  bar.dataset.page = next.dataset.page;
  const current = next.querySelector('[data-kotbo-nav][aria-current]')?.dataset.kotboNav;
  for (const tab of bar.querySelectorAll('[data-kotbo-nav]')) {
    const isCurrent = tab.dataset.kotboNav === current;
    tab.classList.toggle('kotbo-tabbar__tab--active', isCurrent);
    if (isCurrent) tab.setAttribute('aria-current', 'page');
    else tab.removeAttribute('aria-current');
  }
}

/** What the server wrote on the body for the page shown. */
let written = Object.keys(document.body.dataset);

/** What the scripts read of the page on the body. */
function followBody({ body: { dataset } }) {
  for (const name of written) if (!(name in dataset)) delete document.body.dataset[name];
  Object.assign(document.body.dataset, dataset);
  written = Object.keys(dataset);
}

/** The menu, the bars and the body. */
function followFrame(page) {
  for (const part of document.querySelectorAll('[data-follows-page]')) {
    const next = page.querySelector(`[data-follows-page="${part.dataset.followsPage}"]`);
    if (!next) continue;
    // One `live_parts.js` draws again too: it knows what it wrote by its element.
    if (part.matches('[data-live-part]')) {
      part.replaceWith(next);
      dress(next);
      continue;
    }
    const scrolled = [...part.querySelectorAll('nav')].map(({ scrollTop }) => scrollTop);
    Object.assign(part.dataset, next.dataset);
    part.replaceChildren(...next.childNodes);
    part.querySelectorAll('nav').forEach((nav, at) => { nav.scrollTop = scrolled[at] ?? 0; });
    applyComputedStyles(part);
    // Its buttons may send a form of htmx.
    window.htmx?.process(part);
  }
  followTabs(page);
  document.getElementById('topbar-inbox')?.replaceWith(page.getElementById('topbar-inbox') ?? '');
  followBody(page);
}

const stamp = (id) => history.replaceState({ ...history.state, kotboPage: id }, '');

function moveHistory(url, how) {
  history.scrollRestoration = 'manual';
  scrolls.set(entry, scrollY);
  if (how === 'link') {
    stamp(entry);
    entry = ++entries;
    history.pushState({ kotboPage: entry }, '', url);
    return;
  }
  if (how === 'reload') history.replaceState(history.state, '', url);
  entry = history.state?.kotboPage ?? ++entries;
  stamp(entry);
}

function scrollFor(url, how) {
  const named = how === 'link' && url.hash && document.getElementById(decodeURIComponent(url.hash.slice(1)));
  if (named) named.scrollIntoView();
  else scrollTo({ top: how === 'link' ? 0 : scrolls.get(entry) ?? 0, behavior: 'instant' });
}

function put(page, styles, url, how, since) {
  leavePage(shown);
  closeWhatIsOver();
  moveHistory(url, how);
  shown = url.href;
  styles.apply();
  main.replaceChildren(...page.getElementById('main-content').childNodes);
  document.title = page.title;
  followFrame(page);
  dress(main);
  startPage({ how, ms: performance.now() - since });
  scrollFor(url, how);
  main.focus({ preventScroll: true });
}

function stopAsking() {
  asking = null;
  main.removeAttribute('aria-busy');
}

/** `load`: how the browser would get there, for a page it has to load. */
async function open(url, how, load) {
  if (!isHere || !opensInPlace(url) || wouldAsk()) return load();
  stopAsking();
  const mine = {};
  asking = mine;
  main.setAttribute('aria-busy', 'true');
  const since = performance.now();
  let styles;
  try {
    const page = (how === 'link' && await takeAhead(url.href)) || await readPage(url);
    if (asking !== mine) return;
    [styles] = await Promise.all([prepareStyles(page), loadScripts(page)]);
    // Another page was asked for, or something was written here, meanwhile.
    if (asking !== mine) return styles.drop();
    if (wouldAsk()) {
      styles.drop();
      return load();
    }
    put(page, styles, url, how, since);
  } catch {
    // The browser shows what it finds there, or why it can't.
    if (asking === mine) load();
  } finally {
    // A page may lead to another one as it starts.
    if (asking === mine) stopAsking();
  }
}

/** Opens the page at `address`. `replaces`: going back doesn't lead to this one. */
export function openPage(address, { replaces = false } = {}) {
  const url = new URL(address, location.href);
  return open(url, replaces ? 'reload' : 'link', () => (replaces ? location.replace(url) : location.assign(url)));
}

/** Reads the page again, as after a write: the member stays where they were. */
export const openAgain = () => open(new URL(location.href), 'reload', () => location.reload());

// ---- what leads to a page

if (isHere) readAhead(opensInPlace, readPage);

// After the scripts of the page, which may keep a click for themselves.
addEventListener('click', (event) => {
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const link = event.target.closest?.('a[href]');
  if (!link || (link.target && link.target !== '_self') || link.hasAttribute('download')) return;
  const url = new URL(link.href);
  if (!isHere || !opensInPlace(url) || (url.hash && withoutHash(url) === withoutHash(location))) return;
  event.preventDefault();
  openPage(url);
});

// The answer to a form that leads elsewhere, or that asks for the page again.
document.addEventListener('htmx:beforeOnLoad', (event) => {
  const { xhr } = event.detail;
  const [address, again] = ['HX-Redirect', 'HX-Refresh'].map((name) => xhr.getResponseHeader(name));
  if (!isHere || (!address && again !== 'true') || xhr.getResponseHeader('HX-Trigger')) return;
  event.preventDefault();
  if (address) openPage(address);
  else openAgain();
});

// The filters and the tabs of a page change its address by themselves.
const noteAddress = () => { if (!asking) shown = location.href; };
addEventListener('click', noteAddress, { capture: true });
for (const type of ['htmx:pushedIntoHistory', 'htmx:replacedInHistory']) document.addEventListener(type, noteAddress);

// Before htmx, which would load the page.
addEventListener('popstate', (event) => {
  if (!isHere) return;
  if (withoutHash(new URL(shown)) === withoutHash(location)) {
    stopAsking();
    return;
  }
  if (!opensInPlace(location) && !entries) return;
  event.stopImmediatePropagation();
  open(new URL(location.href), 'history', () => location.reload());
});
// The browser finds the place of a page it loads by itself.
addEventListener('pagehide', () => { history.scrollRestoration = 'auto'; });
