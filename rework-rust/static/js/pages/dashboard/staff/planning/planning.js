// The planning: it is drawn again in place when its period or its view changes,
// after a write and when something changes on the server. The page is loaded
// whole only for its dialogs.
import { followChanges } from 'kotbo/live';
import { notices } from 'kotbo/notices';
import { isDragging, drawGhost, followPointer, slotAt, writtenAt } from 'kotbo/planning-drag';
import { askRemoval, closeBubble, openBubble } from 'kotbo/planning-bubble';
import { draftOf, fillDraft, prepareForms, saveDraft, takeDraft, withDates } from 'kotbo/planning-forms';
import { send } from 'kotbo/send';
import { applyComputedStyles } from 'kotbo/styles';
import { isWaiting, runLater } from 'kotbo/undo';

const MINUTE = 60_000;
const SLOT = 30;
const FIRST_HOUR_SEEN = 8;
const RETRY = 2000;
const SWIPE = 70;
const KEPT = ['view', 'who', 'hide', 'colors', 'weekend'];
/** What opens over the page: these addresses load it whole. */
const OPENS = ['new', 'open', 'edit', 'share', 'calls'];
/** What has a whole sheet, and not only a bubble. */
const WITH_SHEET = /^(meeting|absence|call|task):/;
const REASONS = ['planning_updated', 'meetings_updated', 'absence_decided', 'events_updated', 'notifications_updated'];

const { lang } = document.documentElement;
const phone = matchMedia('(max-width: 640px)');
const viewKey = () => `kotbo.planning.${phone.matches ? 'phone.' : ''}${document.body.dataset.guild}`;
const LATER_KEY = 'kotbo.planning.snoozed';
const SCROLL_KEY = 'kotbo.planning.scroll';

let page = document.querySelector('.plan');
const { zone, api } = page.dataset;
const texts = JSON.parse(page.dataset.texts);
document.body.dataset.undoLabel = texts.cancel;

function stored(storage, key) {
  try {
    return JSON.parse(storage.getItem(key)) ?? {};
  } catch {
    return {};
  }
}

/* The view, the people and the layers are those of the last visit. */
function remember(query) {
  localStorage.setItem(viewKey(), JSON.stringify(Object.fromEntries(KEPT.filter((name) => query.has(name)).map((name) => [name, query.get(name)]))));
}

/** The address to open instead of the present one, if any: a phone shows a day
    where a screen shows a week. */
function betterAddress() {
  const query = new URLSearchParams(location.search);
  if (!location.search) for (const [name, value] of Object.entries(stored(localStorage, viewKey()))) if (KEPT.includes(name)) query.set(name, value);
  const view = query.get('view') ?? 'week';
  if (phone.matches && ['week', 'month'].includes(view)) query.set('view', 'day');
  if (!phone.matches && view === 'day') query.set('view', 'week');
  return query.toString() === new URLSearchParams(location.search).toString() ? undefined : `${location.pathname}?${query}`;
}

/* The grid opens on the working hours, then stays where it was. */
const gridOf = () => page.querySelector('[data-plan-scroll]');
let scrolled = stored(sessionStorage, SCROLL_KEY);
function keepScroll() {
  const grid = gridOf();
  // From one height to another: a day is taller on phones.
  if (grid) scrolled = { at: grid.scrollTop / grid.scrollHeight, left: page.querySelector('.plan-week').scrollLeft };
}
function scrollBack() {
  const grid = gridOf();
  if (!grid) return;
  grid.scrollTop = grid.scrollHeight * (scrolled.at ?? (FIRST_HOUR_SEEN - 0.25) / 24);
  page.querySelector('.plan-week').scrollLeft = scrolled.left ?? 0;
}

/* What is shown. */
function prepareDisplay() {
  const display = page.querySelector('[data-plan-display]');
  const layers = [...display.querySelectorAll('[data-layer]')];
  const people = [...display.querySelectorAll('[data-person]')];
  const groups = [...display.querySelectorAll('[data-picks-all]')].map((all) => ({ all, members: [...all.closest('fieldset').querySelectorAll('[data-person]')] }));

  function followGroups() {
    for (const { all, members } of groups) {
      const picked = members.filter(({ checked }) => checked).length;
      all.checked = picked === members.length;
      all.indeterminate = picked > 0 && !all.checked;
    }
  }
  const picksOf = () => [...layers, ...people].map(({ checked }) => checked).join();
  let applied = picksOf();
  followGroups();
  display.addEventListener('change', ({ target }) => {
    const group = groups.find(({ all }) => all === target);
    for (const member of group?.members ?? []) member.checked = target.checked;
    followGroups();
  });
  display.addEventListener('submit', () => {
    applied = picksOf();
    const picked = people.filter(({ checked }) => checked);
    display.elements.hide.value = layers.filter(({ checked }) => !checked).map(({ value }) => value).join();
    display.elements.who.value = picked.length === people.length || !picked.length ? 'all' : picked.map(({ value }) => value).join();
    if (display.matches(':popover-open')) display.hidePopover();
  });
  display.addEventListener('toggle', ({ newState }) => {
    if (newState === 'closed' && display.isConnected && picksOf() !== applied) display.requestSubmit();
  });
}

/* The meeting of today without an answer, unless it was put off. */
const inviteOf = () => page.querySelector('[data-plan-invite]');
function showInvite() {
  const invite = inviteOf();
  if (!invite) return;
  const now = Date.now();
  invite.hidden = now >= Date.parse(invite.dataset.starts) || (stored(localStorage, LATER_KEY)[invite.dataset.planInvite] ?? 0) > now;
}
setInterval(showInvite, MINUTE / 2);

function putOff(later) {
  const { planInvite: id, starts, reminders, reminder, laterText } = inviteOf().dataset;
  const startsAt = Date.parse(starts);
  const now = Date.now();
  const wanted = later === 'before' ? startsAt - 15 * MINUTE : now + Number(later) * MINUTE;
  // Never once it has begun.
  const at = Math.max(now + MINUTE, Math.min(wanted, startsAt - MINUTE));
  const waiting = Object.entries(stored(localStorage, LATER_KEY)).filter(([, until]) => until > now);
  const keep = (until) => {
    localStorage.setItem(LATER_KEY, JSON.stringify(Object.fromEntries([...waiting, ...until])));
    showInvite();
  };
  runLater({
    text: laterText.replace('{time}', new Intl.DateTimeFormat(lang, { hour: '2-digit', minute: '2-digit', timeZone: zone }).format(at)),
    apply: () => keep([[id, at]]),
    async commit() {
      try {
        await send('POST', reminders, { ...JSON.parse(reminder), targetTime: new Date(at).toISOString() });
      } catch (error) {
        notices.error(error.reason || document.body.dataset.saveFailed);
        throw error;
      }
    },
    revert: () => keep([]),
  });
}

/* A task to put on a day, on phones: its button, then a tap on the hours. */
let armed;
function arm(todo) {
  armed = todo;
  const line = page.querySelector('[data-plan-armed]');
  line.hidden = !armed;
  if (armed) line.firstElementChild.textContent = `${texts.armed} ${armed.title}`;
}

/** Beside the planning, or over it on phones. */
const sideOf = () => page.querySelector('#plan-side');

/** What each drawing of the planning needs. */
function prepare() {
  prepareDisplay();
  showInvite();
  arm(armed);
  if (phone.matches) sideOf().popover = 'auto';
  else sideOf().removeAttribute('popover');
  scrollBack();
}

const isBusy = () => Boolean(isDragging() || isWaiting() || document.querySelector('dialog[open], :popover-open:not(.undo)') || document.activeElement?.closest('.plan :is(input, textarea, select)'));

const wordsOf = (element) => element.getAttribute('aria-label') ?? element.textContent.trim();

let drawn = 0;
/** Draws the planning of `address`; `isAsked`: by the member, who waits for it. */
async function draw(address, { isAsked = false } = {}) {
  const turn = ++drawn;
  if (isAsked) page.setAttribute('aria-busy', 'true');
  const response = await fetch(address).catch(() => null);
  const html = response?.ok && !response.redirected ? await response.text() : '';
  if (turn !== drawn) return;
  page.removeAttribute('aria-busy');
  const whole = new DOMParser().parseFromString(html, 'text/html');
  const next = whole.querySelector('.plan');
  if (!next) {
    if (isAsked) location.assign(address);
    return;
  }
  if (!isAsked && isBusy()) {
    refreshSoon();
    return;
  }
  const focused = page.contains(document.activeElement) ? document.activeElement : undefined;
  const hadSide = sideOf().matches(':popover-open');
  keepScroll();
  page.replaceWith(next);
  page = next;
  applyComputedStyles(page);
  prepare();
  const poster = document.querySelector('[data-poster]');
  if (poster) poster.dataset.month = whole.querySelector('[data-poster]')?.dataset.month ?? poster.dataset.month;
  if (hadSide && phone.matches) sideOf().showPopover();
  if (focused) [...page.querySelectorAll(focused.localName)].find((element) => wordsOf(element) === wordsOf(focused))?.focus({ preventScroll: true });
}

let retry;
function refreshSoon() {
  clearTimeout(retry);
  retry = setTimeout(refresh, RETRY);
}
/** Brings the planning up to date, once the member is done with what is open. */
function refresh() {
  if (isBusy()) refreshSoon();
  else draw(location.href);
}

function go(address) {
  history.pushState(null, '', address);
  remember(new URLSearchParams(location.search));
  // A task to put stays so on another day, not elsewhere.
  draw(address, { isAsked: true });
}

/** Whether `link` only shows something else of the planning. */
const isWithin = (link) => {
  const url = new URL(link.href, location.href);
  return !link.target && url.origin === location.origin && url.pathname === location.pathname && !OPENS.some((name) => url.searchParams.has(name));
};

const pointer = followPointer({
  zone,
  texts,
  adds,
  asks: askRemoval,
  written: () => draw(location.href, { isAsked: true }),
});

/** The hours from `from` to `until` of `track` are for something new. */
function adds(track, from, until) {
  const address = new URL(track.dataset.adds, location.href);
  address.searchParams.set('at', writtenAt(track.dataset.day, from));
  address.searchParams.set('until', writtenAt(track.dataset.day, until));
  const ghost = drawGhost(track, from, until);
  openBubble(address.href, ghost, () => ghost.remove());
}

function openItem(link, event) {
  const isWhole = WITH_SHEET.test(link.dataset.item) && (phone.matches || link.closest('.plan-day'));
  if (isWhole) return;
  event.preventDefault();
  openBubble(link.href, link);
}

// Whether that click only closes what was open: it is closed once it arrives.
let closes = false;
addEventListener('pointerdown', () => { closes = Boolean(document.querySelector(':popover-open:not(.undo)')); }, { capture: true });

document.addEventListener('click', (event) => {
  const { target } = event;
  if (!target.closest('.plan') || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const later = target.closest('[data-later]')?.dataset.later;
  if (later) return putOff(later);
  if (target.closest('[data-disarms]')) return arm();
  const arms = target.closest('[data-arms]');
  if (arms) {
    const todo = arms.closest('li').querySelector('[data-todo]');
    arm({ writes: todo.dataset.todo, title: todo.querySelector('b').textContent });
    if (sideOf().matches(':popover-open')) sideOf().hidePopover();
    // The day has the hours to tap.
    if (!page.querySelector('.plan-week')) [...page.querySelectorAll('.plan-bar__views--phone a')][0].click();
    return;
  }
  const link = target.closest('a');
  if (link?.dataset.item) return openItem(link, event);
  if (link) {
    if (event.defaultPrevented || !isWithin(link)) return;
    event.preventDefault();
    return go(link.href);
  }
  const track = target.closest('[data-track]');
  if (!track || closes) return;
  const at = slotAt(track, event);
  if (!armed) return adds(track, at, at + SLOT);
  const { writes } = armed;
  arm();
  pointer.placeTodo(writes, track, at);
});

/* The search, the day to go to and what is shown are forms. */
document.addEventListener('submit', (event) => {
  const form = event.target;
  if (form.method !== 'get' || !form.closest('.plan')) return;
  event.preventDefault();
  const query = new URLSearchParams(new FormData(form));
  // An empty `hide` hides nothing.
  for (const [name, value] of [...query]) if (!value && name !== 'hide') query.delete(name);
  go(`${location.pathname}?${query}`);
});
addEventListener('popstate', () => draw(location.href, { isAsked: true }));

/* A write shows at once, without the page being loaded again. */
document.addEventListener('kotbo:written', (event) => {
  const dialog = event.target.closest?.('dialog');
  const { goesTo } = event.detail;
  // The dialog itself has to show it.
  if (dialog?.open && !goesTo) return;
  event.preventDefault();
  dialog?.close();
  closeBubble();
  if (goesTo) history.replaceState(null, '', goesTo);
  draw(location.href, { isAsked: true });
});
for (const dialog of document.querySelectorAll('dialog[data-closes-to]')) {
  // Its fields have the names of those of the bubble.
  dialog.addEventListener('close', () => dialog.remove());
}

/* ← → and N. */
document.addEventListener('keydown', (event) => {
  if (event.metaKey || event.ctrlKey || event.altKey || document.querySelector('dialog[open], :popover-open:not(.undo)')) return;
  if (event.target.closest('input, textarea, select')) return;
  const link = [...page.querySelectorAll('[data-key]')].find(({ dataset }) => dataset.key.toLowerCase() === event.key.toLowerCase());
  if (!link) return;
  event.preventDefault();
  link.click();
});

/* A finger that crosses the day goes to the next one. */
let touched;
document.addEventListener('touchstart', ({ touches, target }) => {
  touched = phone.matches && touches.length === 1 && target.closest('.plan__view') ? touches[0] : undefined;
}, { passive: true });
document.addEventListener('touchend', ({ changedTouches: [end] }) => {
  if (!touched) return;
  const across = end.clientX - touched.clientX;
  const isSwipe = Math.abs(across) > SWIPE && Math.abs(end.clientY - touched.clientY) < Math.abs(across) / 2;
  touched = undefined;
  if (isSwipe) page.querySelector(`[data-key="${across < 0 ? 'ArrowRight' : 'ArrowLeft'}"]`).click();
}, { passive: true });

/* What goes with a meeting that is deleted. */
document.addEventListener('change', ({ target }) => {
  const dialog = target.closest('#plan-delete');
  if (!dialog) return;
  const button = dialog.querySelector('[data-plan-deletes]');
  const boxes = [...dialog.querySelectorAll('[data-with]')];
  button.dataset.writes = `${button.dataset.planDeletes}?${new URLSearchParams(boxes.map(({ dataset, checked }) => [dataset.with, checked]))}`;
});

/* The form the page opened with. */
const whole = document.getElementById('plan-new');
const draft = takeDraft();
prepareForms(document);
if (whole) {
  fillDraft(whole, draft);
  whole.querySelector('.tabs')?.addEventListener('click', ({ target }) => {
    const kind = target.closest('a');
    if (kind) kind.href = withDates(kind.href, whole);
    saveDraft({ ...draft, ...draftOf(whole) });
  });
}

const better = betterAddress();
if (better) {
  location.replace(better);
} else {
  if (location.search) remember(new URLSearchParams(location.search));
  prepare();
  addEventListener('pagehide', () => {
    keepScroll();
    sessionStorage.setItem(SCROLL_KEY, JSON.stringify(scrolled));
  });
  followChanges(REASONS, refresh);
  phone.addEventListener('change', () => {
    const address = betterAddress();
    if (address && !isBusy()) go(address);
    else prepare();
  });
}
