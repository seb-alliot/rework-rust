// The logs (`components/logs/feed.html`): what htmx draws again keeps its open menu, its
// search and its place; the days unfold, all of them at once for who asks; the entry
// picked opens beside the list; a list pulled from its end brings the days before.
import { followChanges } from 'kotbo/live';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { placeByButton } from 'kotbo/place';

const NARROWEST_SEARCH = 220;
/** Showing more three times within ten seconds: everything is wanted. */
const BURST = 3;
const BURST_WITHIN = 10_000;
/** The browser goes no further alone. */
const MOST_ENTRIES = 3000;
const PULL_ENOUGH = 52;
const PULL_MOST = 90;

const wide = matchMedia('(min-width: 768px)');
const feed = () => document.getElementById('logs-feed');
const detail = () => document.getElementById('log-detail');

/** Those of this visit. */
let showsAll = false;
let isBurstAsked = false;
let clicks = [];

/* The tools stand in the header on a wide screen. */
function placeTools() {
  const slot = document.querySelector('[data-logs-tools-slot]');
  const own = feed()?.querySelector('[data-logs-tools]');
  const tools = own ?? slot?.querySelector('[data-logs-tools]');
  if (!slot || !tools) return;
  if (wide.matches) slot.replaceChildren(tools);
  else {
    feed()?.prepend(tools);
    slot.replaceChildren();
  }
}

/* The most recent part is at the end. */
function showLastPart() {
  const strip = document.querySelector('[data-logs-strip]');
  if (!strip) return;
  strip.scrollLeft = strip.scrollWidth;
  strip.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

function unfold(day) {
  for (const entry of day.querySelectorAll('[data-folded][hidden]')) {
    entry.hidden = false;
    entry.classList.add('is-unfolded');
  }
  day.querySelector('[data-unfolds-day]')?.remove();
}

function expand() {
  if (!showsAll && !feed()?.hasAttribute('data-expands')) return;
  for (const day of document.querySelectorAll('[data-logs-day]')) unfold(day);
  // Each answer calls it again.
  if (document.querySelectorAll('[data-log-entry]').length < MOST_ENTRIES) document.querySelector('[data-more-days]')?.click();
}

function noteMore() {
  if (showsAll || isBurstAsked || feed()?.hasAttribute('data-expands')) return;
  const now = Date.now();
  clicks = [...clicks.filter((at) => now - at < BURST_WITHIN), now];
  if (clicks.length < BURST) return;
  isBurstAsked = true;
  document.getElementById('logs-expand')?.showModal();
}

function pressPicked() {
  const picked = detail()?.querySelector('[data-log-detail]')?.dataset.logDetail;
  for (const entry of document.querySelectorAll('[data-log-entry]')) entry.setAttribute('aria-pressed', String(entry.dataset.logEntry === picked));
}

function closeDetail() {
  const pressed = document.querySelector('[data-log-entry][aria-pressed="true"]');
  detail()?.replaceChildren();
  showDetail();
  pressPicked();
  pressed?.focus();
}

/* On a phone, the entry picked is in a sheet (`bottom_sheet.js`). */
function showDetail() {
  const sheet = detail();
  if (!sheet) return;
  if (wide.matches || !sheet.childElementCount) sheet.removeAttribute('popover');
  else {
    sheet.popover = 'manual';
    if (!sheet.matches(':popover-open')) sheet.showPopover();
  }
}

/* A track that scrolls shows what is picked. */
function showPickedChoices() {
  for (const track of document.querySelectorAll('.segmented--sliding')) {
    const picked = track.querySelector('.segmented__option:has(:checked)');
    if (picked && track.scrollWidth > track.clientWidth) track.scrollLeft = picked.offsetLeft - (track.clientWidth - picked.offsetWidth) / 2;
  }
}

function start() {
  placeTools();
  showLastPart();
  showPickedChoices();
  pressPicked();
  showDetail();
  expand();
}

/* A second click on an entry closes it: heard before htmx asks for it. */
document.addEventListener('click', (event) => {
  const entry = event.target.closest('[data-log-entry][aria-pressed="true"]');
  if (!entry) return;
  event.preventDefault();
  event.stopPropagation();
  closeDetail();
}, { capture: true });

document.addEventListener('click', async ({ target, isTrusted }) => {
  const day = target.closest('[data-unfolds-day]')?.closest('[data-logs-day]');
  if (day) {
    unfold(day);
    noteMore();
  } else if (isTrusted && target.closest('[data-more-days]')) noteMore();
  else if (target.closest('[data-closes-log]')) closeDetail();
  else if (target.closest('[data-expands-logs]')) {
    showsAll = true;
    expand();
  } else if (target.closest('[data-closes-menu]')) target.closest('[popover]')?.hidePopover();
  const copied = target.closest('[data-copies-link][data-says]');
  if (!copied) return;
  try {
    await navigator.clipboard.writeText(copied.dataset.copiesLink);
    notices.success(copied.dataset.says);
  } catch {
    notices.error(copied.dataset.fails);
  }
});

document.addEventListener('keydown', (event) => {
  if (event.key !== 'Escape' || event.defaultPrevented || document.querySelector('dialog[open], [popover]:popover-open')) return;
  if (detail()?.childElementCount) closeDetail();
});

/* A menu of several choices stays open as the page is drawn again, on the same choice. */
let open = [];
let focused = '';
document.addEventListener('htmx:beforeSwap', ({ detail: { target } }) => {
  if (target !== feed()) return;
  open = [...target.querySelectorAll('[data-stays-open]:popover-open')].map(({ id }) => id);
  focused = document.activeElement?.closest('[data-stays-open]') ? document.activeElement.id : '';
});
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id === 'logs-feed') {
    // The view, or "clear all", may have changed it.
    const search = document.getElementById('logs-query');
    if (search && search !== document.activeElement) search.value = target.dataset.query;
    start();
    const last = document.getElementById(focused);
    for (const id of open) {
      const menu = document.getElementById(id);
      // `menu.js` goes to the first choice as it opens.
      if (menu?.contains(last)) menu.addEventListener('toggle', () => last.focus(), { once: true });
      menu?.showPopover();
    }
    open = [];
    focused = '';
  } else if (target.closest('.logs-days')) expand();
  else if (target.closest('#log-detail')) {
    pressPicked();
    showDetail();
  }
});
document.addEventListener('kotbo:added', showPickedChoices);
document.addEventListener('change', ({ target }) => {
  if (target.closest('.segmented--sliding')) showPickedChoices();
});

// `toggle` doesn't bubble.
document.addEventListener('toggle', ({ target, newState }) => {
  if (newState === 'open') return;
  if (target.id === 'logs-period-menu') pickRange(target, false);
  else if (target.id === 'log-detail' && !wide.matches && target.childElementCount) closeDetail();
}, { capture: true });

/* The days of a period are picked in the place of the list of its lengths. */
function pickRange(menu, isPicking = true) {
  const form = menu.querySelector('[data-logs-range]');
  if (form.hidden === !isPicking) return;
  form.hidden = !isPicking;
  menu.querySelector('[data-period-choices]').hidden = isPicking;
  if (!isPicking) form.reset();
}
document.addEventListener('click', (event) => {
  const button = event.target.closest('[data-picks-range]');
  if (!button) return;
  // `menu.js` closes the menu of a button clicked.
  event.stopPropagation();
  const menu = button.closest('[popover]');
  pickRange(menu);
  placeByButton(menu, document.querySelector(`[popovertarget="${menu.id}"]`));
  menu.querySelector('.date-range__day[tabindex="0"]')?.focus({ preventScroll: true });
}, { capture: true });
document.addEventListener('range:cancel', ({ target }) => {
  const menu = target.closest('[popover]');
  if (menu?.id !== 'logs-period-menu') return;
  pickRange(menu, false);
  placeByButton(menu, document.querySelector(`[popovertarget="${menu.id}"]`));
  menu.querySelector('[data-picks-range]').focus();
});
/* The file is asked for by the browser, not by htmx, which only follows the summary. */
document.addEventListener('submit', ({ target }) => {
  if (target.matches('[data-logs-export]')) setTimeout(() => target.closest('dialog')?.close());
});

/* Pulled from its end: it resists more and more. */
let pull;
const stretched = (distance) => (distance <= 0 ? 0 : Math.round(PULL_MOST * (1 - Math.exp(-distance / 150))));
function showPull(length) {
  const mark = document.querySelector('[data-logs-pull]');
  const content = document.querySelector('.logs-feed__content');
  if (!mark || !content) return;
  const isReady = length >= PULL_ENOUGH;
  content.style.transform = length ? `translateY(${-length}px)` : '';
  mark.hidden = !length;
  mark.classList.toggle('is-ready', isReady);
  mark.style.opacity = Math.min(1, length / 40);
  mark.querySelector('.logs-pull__mark').style.transform = `scale(${0.6 + Math.min(1, length / PULL_ENOUGH) * 0.4}) rotate(${isReady ? 180 : length * 2.4}deg)`;
  const said = mark.querySelector('.logs-pull__text');
  said.textContent = isReady ? said.dataset.release : said.dataset.pull;
}
addEventListener('touchstart', ({ touches, target }) => {
  const list = target.closest?.('[data-logs-list]');
  const isAtEnd = list && list.getBoundingClientRect().bottom <= innerHeight - 8;
  pull = !wide.matches && touches.length === 1 && isAtEnd && !detail()?.childElementCount && document.querySelector('[data-more-days]:not(:disabled)')
    ? { x: touches[0].clientX, y: touches[0].clientY, length: 0 } : undefined;
}, { passive: true });
addEventListener('touchmove', ({ touches }) => {
  if (!pull) return;
  const across = touches[0].clientX - pull.x;
  const up = pull.y - touches[0].clientY;
  if (!pull.isUp) {
    if (Math.max(Math.abs(across), Math.abs(up)) < 8) return;
    // Sideways, it is no pull.
    if (Math.abs(across) > Math.abs(up)) { pull = undefined; return; }
    pull.isUp = true;
  }
  pull.length = stretched(up);
  showPull(pull.length);
}, { passive: true });
for (const type of ['touchend', 'touchcancel']) {
  addEventListener(type, () => {
    if (!pull) return;
    const isEnough = type === 'touchend' && pull.length >= PULL_ENOUGH;
    pull = undefined;
    showPull(0);
    if (isEnough) document.querySelector('[data-more-days]')?.click();
  });
}

wide.addEventListener('change', () => {
  placeTools();
  showDetail();
});

onPage('.logs-page[data-logs]', (page, signal) => {
  showsAll = false;
  isBurstAsked = false;
  clicks = [];
  const reasons = page.querySelector('[data-logs-news]')?.dataset.logsNews.split(' ').filter(Boolean) ?? [];
  if (reasons.length) followChanges(reasons, () => document.querySelector('[data-logs-news]')?.dispatchEvent(new Event('kotbo:news')), { signal });
  const search = document.querySelector('[data-logs-search]');
  if (search) new ResizeObserver(() => search.classList.toggle('is-compact', wide.matches && search.clientWidth < NARROWEST_SEARCH)).observe(search);
  start();
});
