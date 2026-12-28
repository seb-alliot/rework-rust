// The page Analytics. Its period, filters and chart settings are in its
// address; the browser keeps the period, the comparison and how the chart is
// drawn, for the next visit.
import { onPage, pageBefore } from 'kotbo/page';
import { openPage } from 'kotbo/show';

const VIEW_KEY = 'kotbo.analytics.view';
const CHART_KEY = 'kotbo.analytics.chart';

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

function keepShown() {
  const params = new URLSearchParams(location.search);
  const period = params.get('period') ?? '30';
  keep(VIEW_KEY, { period: period === 'custom' ? '30' : period, compare: params.get('compare') !== '0' });
  keep(CHART_KEY, {
    step: params.get('step') ?? 'auto',
    view: params.get('view') ?? 'line',
    smooth: params.get('smooth') === '1',
    forecast: params.get('forecast') === '1',
  });
}

onPage('#analytics', (_, signal) => {
  // Coming from another page to a bare address: the settings kept last time.
  const page = location.pathname.replace(/\/analytics(\/.*)?$/, '/analytics');
  const before = pageBefore();
  const fromInside = before && new URL(before).pathname.startsWith(page);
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
    if ([...kept].length > 0) openPage(`${location.pathname}?${kept}`, { replaces: true });
  } else {
    keepShown();
  }

  // The form of a note opens under the toolbar of its card.
  document.addEventListener('click', ({ target }) => {
    const toggle = target.closest('[data-toggles-note]');
    if (!toggle) return;
    const card = toggle.closest('.chart-card');
    const note = card.querySelector('.chart-card__note');
    note.hidden = !note.hidden;
    card.querySelector('.chart-card__add-note')?.setAttribute('aria-expanded', String(!note.hidden));
    if (!note.hidden) note.querySelector('[name="label"]').focus();
  }, { signal });

  // On a phone, the views of a category are picked in a list: as their tabs are.
  document.addEventListener('change', ({ target }) => {
    if (!target.matches('[data-goes-to-option]')) return;
    const tabs = [...document.querySelectorAll('#analytics .anx-block__head a')];
    const tab = tabs.find((link) => link.getAttribute('href') === target.value);
    if (tab) tab.click();
    else openPage(target.value);
  }, { signal });

  // The views take each other's place; a link to another page opens it whole.
  document.addEventListener('htmx:confirm', (event) => {
    const { verb, path, elt } = event.detail;
    if (verb !== 'get' || !elt.matches('#analytics a')) return;
    const { pathname } = new URL(path, location.href);
    const isView = pathname.startsWith(page) && /^(\/[^/]+)?\/?$/.test(pathname.slice(page.length));
    if (isView) return;
    event.preventDefault();
    openPage(path);
  }, { signal });

  // The view asked for once the page is there never came: its place says so.
  const sayUnread = ({ detail: { target } }) => {
    if (target?.id !== 'analytics-view') return;
    for (const part of target.querySelectorAll('[data-while-awaited]')) part.hidden = true;
    for (const part of target.querySelectorAll('[data-if-unread]')) part.hidden = false;
  };
  for (const type of ['htmx:responseError', 'htmx:sendError']) document.addEventListener(type, sayUnread, { signal });

  // Another view, or another period: kept as it was when the page opened.
  document.addEventListener('kotbo:added', ({ target }) => {
    if (target.id === 'analytics') keepShown();
  }, { signal });
});
