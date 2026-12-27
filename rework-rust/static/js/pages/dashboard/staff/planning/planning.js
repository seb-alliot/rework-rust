// The planning: it is drawn again in place when its period or its view changes and
// when something changes on the server; htmx draws it after a write. The page is
// opened again only for its dialogs.
import { followChanges } from 'kotbo/live';
import { onPage } from 'kotbo/page';
import { isDragging, drawGhost, followPointer, slotAt, writtenAt } from 'kotbo/planning-drag';
import { askRemoval, closeWritten, fillAgain, keepWaiting, openBubble } from 'kotbo/planning-bubble';
import { draftOf, fillDraft, prepareForms, saveDraft, sendForm, takeDraft, withDates } from 'kotbo/planning-forms';
import { openPage } from 'kotbo/show';
import { applyComputedStyles } from 'kotbo/styles';
import { putOff, showInvite, stored } from 'kotbo/planning-invite';
import 'kotbo/planning-fields';
import { isWaiting } from 'kotbo/undo';

const SLOT = 30;
const FIRST_HOUR_SEEN = 8;
const RETRY = 2000;
const SWIPE = 70;
const KEPT = ['view', 'who', 'hide', 'colors', 'weekend', 'step'];
/** What opens over the page: these addresses open it again. */
const OPENS = ['new', 'open', 'edit', 'share', 'calls', 'polls', 'availability'];
/** What has a whole sheet, and not only a bubble. */
const WITH_SHEET = /^(meeting|absence|call|task):/;
const REASONS = ['planning_updated', 'meetings_updated', 'absence_decided', 'events_updated', 'notifications_updated'];

const { lang } = document.documentElement;
const phone = matchMedia('(max-width: 767px)');
const viewKey = () => `kotbo.planning.${phone.matches ? 'phone.' : ''}${document.body.dataset.guild}`;
const SCROLL_KEY = 'kotbo.planning.scroll';

onPage('#plan', (opened, signal) => {
  let page = opened;
  const { zone } = page.dataset;
  const texts = JSON.parse(page.dataset.texts);
  const { undoLabel } = document.body.dataset;
  document.body.dataset.undoLabel = texts.cancel;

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
  function saveScroll() {
    keepScroll();
    sessionStorage.setItem(SCROLL_KEY, JSON.stringify(scrolled));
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

  function dress() {
    applyComputedStyles(page);
    prepare();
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
      if (isAsked) openPage(address);
      return;
    }
    if (!isAsked && isBusy()) {
      refreshSoon();
      return;
    }
    const focused = page.contains(document.activeElement) ? document.activeElement : undefined;
    const hadSide = sideOf().matches(':popover-open');
    keepScroll();
    keepWaiting(page);
    page.replaceWith(next);
    page = next;
    page.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    dress();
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
    signal,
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
  addEventListener('pointerdown', () => { closes = Boolean(document.querySelector(':popover-open:not(.undo)')); }, { capture: true, signal });

  document.addEventListener('click', (event) => {
    const { target } = event;
    if (!target.closest('.plan') || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const later = target.closest('[data-later]')?.dataset.later;
    if (later) return putOff(later, zone);
    if (target.closest('[data-disarms]')) return arm();
    const arms = target.closest('[data-arms]');
    if (arms) {
      const todo = arms.closest('li').querySelector('[data-todo]');
      arm({ address: todo.dataset.todo, title: todo.querySelector('b').textContent });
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
    const { address } = armed;
    arm();
    pointer.placeTodo(address, track, at);
  }, { signal });

  /* The search, the day to go to and what is shown are forms. */
  document.addEventListener('submit', (event) => {
    const form = event.target;
    if (form.method !== 'get' || !form.closest('.plan')) return;
    event.preventDefault();
    const query = new URLSearchParams(new FormData(form));
    // An empty `hide` hides nothing.
    for (const [name, value] of [...query]) if (!value && name !== 'hide') query.delete(name);
    go(`${location.pathname}?${query}`);
  }, { signal });
  addEventListener('popstate', () => draw(location.href, { isAsked: true }), { signal });

  /* A write draws the planning again, and what is open over it. */
  let hadSide = false;
  document.addEventListener('htmx:beforeSwap', ({ detail }) => {
    if (detail.target !== page || !detail.shouldSwap) return;
    // What was being drawn is out of date.
    drawn += 1;
    hadSide = sideOf().matches(':popover-open');
    keepScroll();
    keepWaiting(page);
  }, { signal });
  document.addEventListener('htmx:afterSwap', ({ target }) => {
    if (target.id !== 'plan') return;
    page = target;
    dress();
    if (hadSide && phone.matches) sideOf().showPopover();
  }, { signal });
  document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
    if (!detail.successful || !target.closest?.('#planning')) return;
    // What the bubble shows changed, and it isn't done with.
    const stays = detail.requestConfig.triggeringEvent?.submitter?.dataset.stays;
    if (stays) fillAgain(stays);
    else if (!('stays' in target.dataset)) closeWritten();
    // The buttons that waited are sent.
    if (target.id === 'plan-deeds') for (const button of target.querySelectorAll('button:not([aria-busy])')) button.remove();
  }, { signal });
  document.addEventListener('close', ({ target }) => {
    // Its fields have the names of those of the bubble.
    if (target.matches('dialog[data-closes-to]')) target.remove();
  }, { capture: true, signal });

  /* ← → and N. */
  document.addEventListener('keydown', (event) => {
    if (event.metaKey || event.ctrlKey || event.altKey || document.querySelector('dialog[open], :popover-open:not(.undo)')) return;
    if (event.target.closest('input, textarea, select')) return;
    const link = [...page.querySelectorAll('[data-key]')].find(({ dataset }) => dataset.key.toLowerCase() === event.key.toLowerCase());
    if (!link) return;
    event.preventDefault();
    link.click();
  }, { signal });

  /* A finger that crosses the day goes to the next one. */
  let touched;
  document.addEventListener('touchstart', ({ touches, target }) => {
    touched = phone.matches && touches.length === 1 && target.closest('.plan__view') ? touches[0] : undefined;
  }, { passive: true, signal });
  document.addEventListener('touchend', ({ changedTouches: [end] }) => {
    if (!touched) return;
    const across = end.clientX - touched.clientX;
    const isSwipe = Math.abs(across) > SWIPE && Math.abs(end.clientY - touched.clientY) < Math.abs(across) / 2;
    touched = undefined;
    if (isSwipe) page.querySelector(`[data-key="${across < 0 ? 'ArrowRight' : 'ArrowLeft'}"]`).click();
  }, { passive: true, signal });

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
    openPage(better, { replaces: true });
  } else {
    if (location.search) remember(new URLSearchParams(location.search));
    prepare();
    addEventListener('pagehide', saveScroll, { signal });
    signal.addEventListener('abort', saveScroll, { once: true });
    followChanges(REASONS, refresh, { signal });
    phone.addEventListener('change', () => {
      const address = betterAddress();
      if (address && !isBusy()) go(address);
      else prepare();
    }, { signal });
  }
  signal.addEventListener('abort', () => {
    drawn += 1;
    clearTimeout(retry);
    document.body.dataset.undoLabel = undoLabel;
  }, { once: true });
});
