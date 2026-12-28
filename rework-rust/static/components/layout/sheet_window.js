// `components/layout/sheet_window.html`: shows the page of a member or of a role in a
// window over this one. The sections of its menu, and the sheets it leads to, open in it
// too. What is written in it reads it again.
import { writeDates } from 'kotbo/dates';
import { onPage } from 'kotbo/page';
import { clearSize, magnet, sizeSheet } from 'kotbo/sheet-magnet';
import { openPage } from 'kotbo/show';
import { applyComputedStyles } from 'kotbo/styles';

const SHEET = /^\/dashboard\/[^/]+\/(?:members\/[^/]+\/case(?:\/[^/]+)?|roles\/[^/]+(?:\/permissions)?)$/;
const SLIDE = { duration: 360, easing: 'cubic-bezier(0.3, 1.35, 0.5, 1)' };
const phone = matchMedia('(max-width: 767px)');
const calm = matchMedia('(prefers-reduced-motion: reduce)');

/** Those of the page shown. */
let dialog;
let content;
const part = (name) => dialog.querySelector(`[data-sheet-part="${name}"]`);

let address = '';
let detent = 'full';
let height = null;
let gestures;
/** What a sheet drawn again keeps. */
let kept = {};

/** The staff's section and the edit of a sanction keep their page: their scripts only
    know what it came with. */
const isShownHere = ({ origin, pathname, searchParams }) => origin === location.origin
  && SHEET.test(pathname) && !pathname.endsWith('/extra') && !searchParams.has('sanction');

function size() {
  if (!phone.matches) return clearSize(dialog);
  sizeSheet(dialog, detent, height);
  dialog.dataset.detent = detent;
}

function showInfo(isShown) {
  dialog.classList.toggle('is-info', isShown);
  dialog.querySelector('[data-sheet-does="info"]').setAttribute('aria-expanded', String(isShown));
}

function follow() {
  gestures?.abort();
  gestures = new AbortController();
  if (phone.matches) {
    magnet(dialog, {
      detent: () => detent,
      drag: (dragged) => {
        height = dragged;
        size();
      },
      release: (next) => {
        if (next === 'closed') return dialog.close();
        detent = next;
        size();
      },
    }, { signal: gestures.signal });
  }
  size();
}

const pathOf = (asked) => new URL(asked, location.href).pathname;
/** `…/members/1`, whatever the section. */
const ownerOf = (asked) => pathOf(asked).split('/').slice(0, 5).join('/');
const picked = (nav) => (nav ? [...nav.querySelectorAll('.tabs__tab')].findIndex((tab) => tab.hasAttribute('aria-current')) : -1);

function show(asked) {
  const next = new URL(asked, location.href).href;
  const isSame = Boolean(address) && ownerOf(address) === ownerOf(next);
  const navs = [...content.querySelectorAll('.sheet-window__nav .tabs')];
  kept = isSame ? {
    group: picked(content.querySelector('.member-sheet__groups .tabs')),
    nav: navs.findIndex((nav) => nav.contains(document.activeElement)),
    ...(pathOf(address) === pathOf(next) && { scroll: content.querySelector('.sheet-window__body')?.scrollTop, isInfo: dialog.classList.contains('is-info') }),
  } : {};
  address = next;
  if (!isSame) {
    content.replaceChildren(dialog.querySelector('[data-sheet-loading]').content.cloneNode(true));
    content.classList.remove('is-dressing');
    showInfo(false);
  }
  if (!dialog.open) {
    detent = 'full';
    height = null;
    dialog.showModal();
    follow();
  }
  content.setAttribute('aria-busy', 'true');
  window.htmx.ajax('GET', next, { source: content, target: content, swap: 'innerHTML ignoreTitle:true show:none', select: '.member-sheet, .member-sheet ~ *' });
}

/** The styles and the scripts of the page asked for that this one hasn't. */
async function bringFiles(page) {
  const has = (selector, name, value) => [...document.querySelectorAll(selector)].some((element) => element[name] === value);
  const links = [...page.querySelectorAll('link[rel="stylesheet"][href]')].filter(({ href }) => !has('link[rel="stylesheet"]', 'href', href));
  const { nonce } = document.querySelector('script[nonce]') ?? {};
  for (const { src } of page.querySelectorAll('script[type="module"][src]')) {
    if (has('script[src]', 'src', src)) continue;
    const script = Object.assign(document.createElement('script'), { type: 'module', src });
    if (nonce) script.nonce = nonce;
    document.head.append(script);
  }
  // Among those of the page, which leave with it (`page_files.js`).
  const end = [...document.querySelectorAll('meta[name="page-styles"]')].at(-1);
  await Promise.all(links.map(({ href }) => new Promise((done) => {
    const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href });
    link.onload = done;
    link.onerror = done;
    end.before(link);
  })));
}

function slideGroups() {
  const groups = content.querySelector('.member-sheet__groups .tabs');
  if (!groups) return;
  const now = picked(groups);
  if (now < 0) return;
  const thumb = document.createElement('span');
  thumb.className = 'segmented__thumb';
  thumb.setAttribute('aria-hidden', 'true');
  groups.style.setProperty('--n', groups.children.length);
  groups.style.setProperty('--i', now);
  groups.prepend(thumb);
  if (kept.group >= 0 && kept.group !== now && !calm.matches) {
    thumb.animate([{ transform: `translateX(${kept.group * 100}%)` }, { transform: `translateX(${now * 100}%)` }], SLIDE);
  }
}

/** The page becomes a window: its menus in a head, the rest under it. */
function arrange() {
  const main = content.querySelector('.member-sheet__main');
  const head = document.createElement('header');
  head.className = 'sheet-window__head';
  head.dataset.grab = '';
  const nav = document.createElement('div');
  nav.className = 'sheet-window__nav';
  while (main.firstElementChild?.matches('.member-sheet__groups, nav.tabs')) nav.append(main.firstElementChild);
  head.append(nav, dialog.querySelector('[data-sheet-close]').content.cloneNode(true));
  const body = document.createElement('div');
  body.className = 'sheet-window__body';
  body.append(...main.childNodes);
  main.append(head, body);

  for (const tabs of nav.querySelectorAll(':scope > .tabs')) {
    const count = tabs.children.length;
    tabs.style.setProperty('--columns', count > 4 ? 3 : count === 4 ? 2 : count);
  }
  slideGroups();

  const card = content.querySelector('.member-sheet__rail .identity-card');
  const name = card?.querySelector('.identity-card__heading h2')?.textContent ?? '';
  const mark = card?.querySelector('.role-sheet__mark, .identity-card__picture > *')?.cloneNode(true);
  part('name').textContent = name;
  part('subtitle').textContent = card?.querySelector('.identity-card__heading p')?.textContent ?? '';
  part('avatar').replaceChildren(...(mark ? [mark] : []));
  applyComputedStyles(part('avatar'));
  dialog.setAttribute('aria-label', name);
  showInfo(Boolean(kept.isInfo));
  if (kept.scroll) body.scrollTop = kept.scroll;
}

onPage('[data-sheet-window]', (found, signal) => {
  dialog = found;
  content = part('content');
  address = '';
  kept = {};
  signal.addEventListener('abort', () => gestures?.abort(), { once: true });

  document.addEventListener('click', (event) => {
    const link = event.target.closest('a[href]');
    if (!link || link.target || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    if (!link.matches('[data-opens-sheet]') && !dialog.contains(link)) return;
    if (!isShownHere(new URL(link.href))) return;
    event.preventDefault();
    event.stopPropagation();
    show(link.href);
  }, { capture: true, signal });
  dialog.addEventListener('sheet:open', ({ detail }) => {
    if (isShownHere(new URL(detail.address, location.href))) show(detail.address);
    else openPage(detail.address);
  });
  dialog.addEventListener('click', ({ target }) => {
    const { sheetDoes } = target.closest('[data-sheet-does]')?.dataset ?? {};
    if (sheetDoes === 'info') {
      showInfo(!dialog.classList.contains('is-info'));
      detent = 'full';
    } else if (sheetDoes === 'resize') detent = detent === 'full' ? 'half' : 'full';
    else return;
    size();
  });
  dialog.addEventListener('close', ({ target }) => {
    // One of its own dialogs closes too.
    if (target !== dialog) return;
    gestures?.abort();
    clearSize(dialog);
    address = '';
    content.replaceChildren();
  });
  // The page under it stays as it is.
  dialog.addEventListener('kotbo:written', (event) => {
    if (event.detail?.goesTo || event.target.dataset?.stays !== undefined) return;
    event.preventDefault();
    event.stopPropagation();
    show(address);
  });

  content.addEventListener('htmx:beforeSwap', (event) => {
    const { detail } = event;
    if (detail.target !== content) return;
    const { xhr, pathInfo, serverResponse } = detail;
    // Closed meanwhile, or another one was asked for.
    if (!dialog.open || new URL(pathInfo.requestPath, location.href).href !== address) {
      detail.shouldSwap = false;
      return;
    }
    const page = new DOMParser().parseFromString(serverResponse, 'text/html');
    if (xhr.status >= 400 || !page.querySelector('.member-sheet')) {
      detail.shouldSwap = false;
      openPage(address);
      return;
    }
    content.classList.add('is-dressing');
    bringFiles(page).then(() => content.classList.remove('is-dressing'));
  });
  // Both are sent from what was filled. A part of the sheet drawn again leaves it arranged.
  const isSheet = ({ target }) => target === content && Boolean(content.querySelector(':scope > .member-sheet'));
  content.addEventListener('htmx:afterSwap', (event) => {
    if (isSheet(event)) arrange();
  });
  content.addEventListener('kotbo:added', (event) => {
    if (!isSheet(event)) return;
    content.removeAttribute('aria-busy');
    writeDates(content);
    if (kept.nav >= 0) content.querySelectorAll('.sheet-window__nav .tabs')[kept.nav]?.querySelector('[aria-current]')?.focus({ preventScroll: true });
  });
  content.addEventListener('htmx:sendError', () => openPage(address));

  phone.addEventListener('change', () => {
    if (dialog.open) follow();
  }, { signal });
});
