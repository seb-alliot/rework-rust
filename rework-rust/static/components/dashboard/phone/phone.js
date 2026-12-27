// The bars of a phone (`components/dashboard/phone/`): `kotbo.js`, the script of the
// shared components, moves their sheets. Here: both are only loaded on a phone, the
// sheets when one is first opened, the pages opened lately are added to the search, and
// the bell follows the one of the top bar.
import { notices } from 'kotbo/notices';

// Of the same version as the style of the page (`kotbo_file` in `src/shared_ui/lib.rs`).
const { search: VERSION } = new URL(document.querySelector('link[href^="/kotbo-ui/kotbo.css"]').href);
const LIBRARY = `/kotbo-ui/kotbo.js${VERSION}`;
/** The key of the Svelte dashboard, written by `command_palette.js`. */
const RECENTS_KEY = 'nav_recents';
const SHEETS = ['kotbo-nav-sheet', 'kotbo-account-sheet', 'kotbo-tabs-sheet', 'phone-servers'];

const phone = matchMedia('(max-width: 767px)');
const bar = document.querySelector('[data-kotbo-tabbar]');

let loading;

async function readSheets() {
  const { guild } = document.body.dataset;
  const address = `/dashboard/${encodeURIComponent(guild)}/phone-sheets?page=${encodeURIComponent(bar.dataset.page)}`;
  const [response] = await Promise.all([fetch(address, { headers: { 'HX-Request': 'true' } }), import(LIBRARY)]);
  if (!response.ok || response.redirected) throw new Error(`${address}: ${response.status}`);
  const content = new DOMParser().parseFromString(await response.text(), 'text/html');
  document.body.append(...[...content.body.children].map((sheet) => document.adoptNode(sheet)));
  document.dispatchEvent(new Event('kotbo:phone-sheets'));
}

const load = () => {
  loading ??= readSheets().catch((failure) => {
    loading = undefined;
    throw failure;
  });
  return loading;
};

/** Again once its sheet is there. `kotbo.js` opens one by a button it takes away at once. */
function press(opener) {
  const isGone = !opener.isConnected;
  if (isGone) document.body.append(opener);
  opener.click();
  if (isGone) opener.remove();
}

// They name the page they were read for.
let isOfAnotherPage = false;
document.addEventListener('kotbo:leaves', () => {
  for (const close of document.querySelectorAll('[data-kotbo-sheet]:not([hidden]) .kotbo-sheet__close')) close.click();
});
document.addEventListener('kotbo:shown', () => { isOfAnotherPage = true; });
function forgetSheets() {
  for (const id of SHEETS) document.getElementById(id)?.remove();
  loading = undefined;
  isOfAnotherPage = false;
}

const openerIn = ({ target }) => {
  const opener = target.closest?.('[data-kotbo-open]');
  const isOurs = opener && SHEETS.includes(opener.dataset.kotboOpen);
  if (isOurs && isOfAnotherPage) forgetSheets();
  return isOurs && !document.getElementById(opener.dataset.kotboOpen) ? opener : null;
};

// A long press on the bar opens the shortcuts under the finger: lifting it must not press
// what has just appeared there.
let isFromBar = false;
document.addEventListener('pointerdown', ({ target }) => {
  isFromBar = bar.contains(target);
}, { capture: true });
document.addEventListener('click', (event) => {
  const isTouch = event.isTrusted && event.detail > 0;
  if (!isTouch || !isFromBar || bar.contains(event.target)) return;
  event.preventDefault();
  event.stopImmediatePropagation();
}, { capture: true });

document.addEventListener('pointerdown', (event) => {
  if (openerIn(event)) load().catch(() => null);
});
document.addEventListener('click', (event) => {
  const opener = openerIn(event);
  if (!opener) return;
  event.stopPropagation();
  load().then(() => press(opener), () => notices.error(document.body.dataset.saveFailed));
}, { capture: true });

function readRecents() {
  try {
    const paths = JSON.parse(localStorage.getItem(RECENTS_KEY));
    return Array.isArray(paths) ? paths : [];
  } catch {
    return [];
  }
}

/** What the search offers before anything is typed, or once nothing is found. */
function suggest(sheet) {
  const part = sheet.querySelector('[data-kotbo-suggestions]');
  const rows = [...sheet.querySelectorAll('[data-kotbo-section="results"]')];
  const rowOf = (path) => rows.find((row) => row.dataset.kotboItem === path);
  const isElsewhere = (row) => row && !row.classList.contains('kotbo-ns__item--active');

  const recent = readRecents().map(rowOf).filter(isElsewhere);
  const pinned = [...sheet.querySelectorAll('[data-kotbo-section="pinned"]:has([aria-pressed="true"])')];
  const first = [...sheet.querySelectorAll('[data-phone-first] > li')];
  const [title, shown] = [[part.dataset.recent, recent], [part.dataset.pinned, pinned], [part.dataset.first, first]].find(([, found]) => found.length) ?? ['', []];

  part.querySelector('h3').textContent = title;
  part.querySelector('ul').replaceChildren(...shown.map((row) => {
    const copy = row.cloneNode(true);
    copy.removeAttribute('data-kotbo-section');
    copy.style.display = '';
    return copy;
  }));
}

document.addEventListener('focusin', ({ target }) => {
  if (target.matches('[data-kotbo-search]')) suggest(target.closest('[data-kotbo-sheet]'));
});
document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-kotbo-search], [data-kotbo-editor-search]')) return;
  const none = target.closest('[data-kotbo-sheet]').querySelector('[data-kotbo-empty]');
  none.textContent = none.dataset.none.replace('{query}', () => target.value.trim());
});

/** The unread notifications, as the bell of the top bar has them. */
function followBell() {
  const bell = document.getElementById('topbar-inbox');
  if (!bell) return;
  const count = bell.querySelector('.topbar__unread')?.textContent.trim() ?? '';
  const inbox = document.querySelector('[data-phone-inbox]');
  inbox.setAttribute('aria-label', bell.getAttribute('aria-label'));
  const mark = inbox.querySelector('.topbar__unread');
  mark.textContent = count;
  mark.hidden = !count;
  for (const badge of document.querySelectorAll('[data-phone-unread]')) {
    const most = Number(badge.dataset.phoneUnread);
    badge.textContent = parseInt(count, 10) > most ? `${most}+` : count;
    badge.hidden = !count;
  }
}
new MutationObserver(followBell).observe(document.querySelector('.topbar'), { childList: true, subtree: true });

const start = () => phone.matches && import(LIBRARY);
start();
phone.addEventListener('change', start);
