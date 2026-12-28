// The card of a curve, `components/analytics/chart_card.html`. On a phone, its
// big figure is swiped from one measure to the next. Out of Analytics, inside
// `[data-keeps-chart]`, it is drawn as it last was: the browser keeps it for
// both.
import { onPage, pageBefore } from 'kotbo/page';
import { openPage } from 'kotbo/show';

const KEY = 'kotbo.analytics.chart';
const DRAWN = ['step', 'view', 'smooth', 'forecast'];
const SWIPE = 50;

const WINDOW = '[data-sheet-window]';

function swipeMeasures(hero) {
  if (hero.dataset.isDressed !== undefined) return;
  hero.dataset.isDressed = '';
  let start;
  hero.addEventListener('touchstart', ({ touches }) => { start = touches[0].clientX; }, { passive: true });
  hero.addEventListener('touchend', ({ changedTouches }) => {
    const moved = changedTouches[0].clientX - start;
    const next = moved < -SWIPE ? hero.dataset.swipeAfter : moved > SWIPE ? hero.dataset.swipeBefore : '';
    if (!next) return;
    if (hero.closest(WINDOW)) hero.dispatchEvent(new CustomEvent('sheet:open', { bubbles: true, detail: { address: next } }));
    else openPage(next);
  });
}
document.querySelectorAll('.chart-card__hero').forEach(swipeMeasures);
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll('.chart-card__hero').forEach(swipeMeasures));

function lastDrawn() {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}');
  } catch {
    return {};
  }
}

/** Remembers how the address draws the card. */
function keepDrawn(params) {
  const drawn = {
    step: params.get('step') ?? 'auto',
    view: params.get('view') ?? 'line',
    smooth: params.get('smooth') === '1',
    forecast: params.get('forecast') === '1',
  };
  try {
    localStorage.setItem(KEY, JSON.stringify(drawn));
  } catch {
    // No storage, as in private browsing: kept for the visit.
  }
}

function followChart() {
  const params = new URLSearchParams(location.search);
  const isAsked = DRAWN.some((name) => params.has(name));
  const before = pageBefore();
  const fromHere = before && new URL(before).pathname === location.pathname;
  if (!isAsked && !fromHere) {
    const { step, view, smooth, forecast } = lastDrawn();
    if (step && step !== 'auto') params.set('step', step);
    if (view && view !== 'line') params.set('view', view);
    if (smooth) params.set('smooth', '1');
    if (forecast) params.set('forecast', '1');
    if (DRAWN.some((name) => params.has(name))) openPage(`${location.pathname}?${params}`, { replaces: true });
    return;
  }
  keepDrawn(params);
}

// The address of the page says nothing of a card in a window over it.
onPage('[data-keeps-chart]', () => {
  if ([...document.querySelectorAll('[data-keeps-chart]')].some((card) => !card.closest(WINDOW))) followChart();
});
// Drawn again by htmx, at the address picked.
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.id !== 'main-content' && target.querySelector('[data-keeps-chart]') && !target.closest(WINDOW)) keepDrawn(new URLSearchParams(location.search));
});
