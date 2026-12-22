// The page Analytics. Its period, filters and chart settings are in its
// address; the browser keeps the period, the comparison and how the chart is
// drawn, for the next visit.
const VIEW_KEY = 'kotbo.analytics.view';
const CHART_KEY = 'kotbo.analytics.chart';
const SWIPE = 50;

const read = (key) => {
  try {
    return JSON.parse(localStorage.getItem(key) ?? '{}');
  } catch {
    return {};
  }
};
const keep = (key, value) => {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // No storage, as in private browsing: kept for the visit.
  }
};

// Coming from another page to a bare address: the settings kept last time.
const page = location.pathname.replace(/\/analytics(\/.*)?$/, '/analytics');
const params = new URLSearchParams(location.search);
const fromInside = document.referrer && new URL(document.referrer).pathname.startsWith(page);
if (!location.search && !fromInside) {
  const view = read(VIEW_KEY);
  const chart = read(CHART_KEY);
  const kept = new URLSearchParams();
  if (view.period && view.period !== '30') kept.set('period', view.period);
  if (view.compare === false) kept.set('compare', '0');
  if (chart.step && chart.step !== 'auto') kept.set('step', chart.step);
  if (chart.view && chart.view !== 'line') kept.set('view', chart.view);
  if (chart.smooth) kept.set('smooth', '1');
  if (chart.forecast) kept.set('forecast', '1');
  if ([...kept].length > 0) location.replace(`${location.pathname}?${kept}`);
} else {
  const period = params.get('period') ?? '30';
  keep(VIEW_KEY, { period: period === 'custom' ? '30' : period, compare: params.get('compare') !== '0' });
  keep(CHART_KEY, {
    step: params.get('step') ?? 'auto',
    view: params.get('view') ?? 'line',
    smooth: params.get('smooth') === '1',
    forecast: params.get('forecast') === '1',
  });
}

// The form of a note opens under the toolbar of its card.
document.addEventListener('click', ({ target }) => {
  const toggle = target.closest('[data-toggles-note]');
  if (!toggle) return;
  const card = toggle.closest('.chart-card');
  const form = card.querySelector('.chart-card__note');
  form.hidden = !form.hidden;
  card.querySelector('.chart-card__add-note')?.setAttribute('aria-expanded', String(!form.hidden));
  if (!form.hidden) form.elements.label.focus();
});

// On a phone, the views of a category are picked in a list.
document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-goes-to-option]')) location.assign(target.value);
});

// On a phone, the big figure is swiped from one measure to the next.
for (const hero of document.querySelectorAll('.chart-card__hero')) {
  let start;
  hero.addEventListener('touchstart', ({ touches }) => { start = touches[0].clientX; }, { passive: true });
  hero.addEventListener('touchend', ({ changedTouches }) => {
    const moved = changedTouches[0].clientX - start;
    const next = moved < -SWIPE ? hero.dataset.swipeAfter : moved > SWIPE ? hero.dataset.swipeBefore : '';
    if (next) location.assign(next);
  });
}
