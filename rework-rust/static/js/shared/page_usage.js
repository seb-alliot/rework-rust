// How the dashboard is used, as `telemetry.ts` of the Svelte dashboard: counters added up
// here and sent every 30 s and when the page is left, to `POST /api/dashboard/telemetry`.
// The page is one of the menu (`data-counted-page`, written by the server); neither what is
// typed, nor an address, nor who a page is about ever leaves. Whatever fails is lost.
//   data-navigation="sidebar"  the links inside lead there from the menu
//   kotbo:counts               an event of another script: `{ event, dimension }`
//   kotbo:answered             the answer to a write (`send_to_server.js`)
const ENDPOINT = '/api/dashboard/telemetry';
const SEND_EVERY = 30_000;
const TICK = 5_000;
/** Nothing done for a minute: nobody is there any more. */
const IDLE_AFTER = 60_000;
const SESSION_KEY = 'kotbo:telemetry:session';
const SOURCE_KEY = 'kotbo:telemetry:source';
/** A source nothing followed isn't that of the next page. */
const SOURCE_LASTS = 10_000;
const MOST_ERRORS = 20;
const MOST_SENT = 200;
const LONGEST_VALUE = 3_600_000;
const LONGEST_DIMENSION = 48;
/** Asked by the page itself, over and over. */
const ASKED_ALONE = /\/(bot-state|notifications\/bell|palette)(\?|$)/;

const counted = JSON.parse(document.body.dataset.countedPage ?? 'null');
const guildId = document.body.dataset.guild ?? '';
const counters = new Map();
let activeMs = 0;
let lastTick = Date.now();
let lastSign = Date.now();
let errors = 0;
let staysHere = false;

/** The tab in the address, only when it is one the page declares. */
function openTab() {
  const root = guildId ? `/dashboard/${guildId}` : '';
  const under = `${root}${counted.page === '/' ? '' : counted.page}/`;
  if (!location.pathname.startsWith(under)) return '';
  const tab = decodeURIComponent(location.pathname.slice(under.length).split('/')[0]);
  return counted.tabs.includes(tab) ? tab.toLowerCase().replace(/[^a-z0-9_-]+/g, '-') : '';
}
let tab = counted ? openTab() : '';

const slug = (value) => value.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
  .replace(/[^a-z0-9_:.-]+/g, '_').replace(/^_+|_+$/g, '').slice(0, LONGEST_DIMENSION);

function count(event, dimension = '', value = 0) {
  const isSession = event.startsWith('session_');
  const entry = {
    guildId,
    page: isSession ? '/' : counted.page,
    tab: event === 'tab_view' ? tab : '',
    feature: isSession ? '' : counted.feature,
    event,
    dimension: slug(dimension),
  };
  const key = Object.values(entry).join('\u0001');
  const counter = counters.get(key) ?? { ...entry, count: 0, valueSum: 0 };
  counter.count += 1;
  counter.valueSum += Math.min(Math.max(Math.round(value), 0), LONGEST_VALUE);
  counters.set(key, counter);
}

function tick() {
  const now = Date.now();
  const elapsed = now - lastTick;
  lastTick = now;
  if (document.visibilityState === 'visible' && now - lastSign <= IDLE_AFTER) activeMs += Math.min(elapsed, TICK * 2);
}

function sendCounters() {
  tick();
  if (activeMs) count('page_time', '', activeMs);
  activeMs = 0;
  const entries = [...counters.values()];
  counters.clear();
  for (let at = 0; at < entries.length; at += MOST_SENT) {
    // `csrf.js` of Runique adds the token.
    fetch(ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ entries: entries.slice(at, at + MOST_SENT) }),
      keepalive: true,
    }).catch(() => {});
  }
}

const bucketOf = (ms) => (ms < 300 ? 'lt300' : ms < 1000 ? '300_1000' : ms < 3000 ? '1000_3000' : 'gt3000');

function failureOf(status) {
  const known = { 0: 'offline', 401: 'unauthorized', 403: 'forbidden', 404: 'not_found', 408: 'timeout', 409: 'conflict', 429: 'rate_limited', 502: 'unavailable', 503: 'unavailable', 504: 'unavailable' };
  return known[status] ?? (status >= 500 ? 'server' : 'client');
}

/** `refused`: the code of a module turned off or a section closed to the member. */
function countAnswer({ method, status, ms, refused }) {
  const isOk = status >= 200 && status < 400;
  if (refused) count('blocked', refused);
  else if (method === 'GET') {
    if (isOk) count('api_latency', bucketOf(ms), ms);
    else count('api_error', failureOf(status));
  } else if (isOk) count('save', method);
  else count('save_error', failureOf(status));
}

// ---- where the member comes from

const cameFrom = (source) => sessionStorage.setItem(SOURCE_KEY, JSON.stringify({ source, at: Date.now() }));

function sourceOfVisit(isNew, navigation) {
  const kept = JSON.parse(sessionStorage.getItem(SOURCE_KEY) ?? 'null');
  sessionStorage.removeItem(SOURCE_KEY);
  if (isNew) return 'entry';
  if (navigation?.type === 'reload') return 'reload';
  if (navigation?.type === 'back_forward') return 'history';
  return kept && Date.now() - kept.at < SOURCE_LASTS ? kept.source : 'link';
}

function countSession() {
  const width = innerWidth;
  const says = (query) => matchMedia(query).matches;
  count('session_start', width < 768 ? 'mobile' : says('(pointer: coarse)') && width < 1280 ? 'tablet' : 'desktop');
  count('session_env', `theme:${window.kotboLooks.modeOf(window.kotboLooks.themeId())}`);
  count('session_env', `locale:${document.documentElement.lang}`);
  count('session_env', width < 640 ? 'vw_lt640' : width < 1024 ? 'vw_640_1024' : width < 1440 ? 'vw_1024_1440' : width < 1920 ? 'vw_1440_1920' : 'vw_gte1920');
  count('session_env', says('(display-mode: standalone)') ? 'display:pwa' : 'display:browser');
  if (says('(prefers-reduced-motion: reduce)')) count('session_env', 'reduced_motion');
}

// ---- how fast the page came

function countSpeed(navigation) {
  if (navigation?.responseStart > 0) count('web_vital', 'ttfb', navigation.responseStart);
  if (navigation?.domInteractive > 0) count('route_load', bucketOf(navigation.domInteractive), navigation.domInteractive);
  const paint = performance.getEntriesByName('first-contentful-paint')[0];
  if (paint) count('web_vital', 'fcp', paint.startTime);
  if (!PerformanceObserver.supportedEntryTypes?.includes('largest-contentful-paint')) return;
  let largest = 0;
  const observer = new PerformanceObserver((list) => {
    for (const { startTime } of list.getEntries()) largest = Math.max(largest, startTime);
  });
  observer.observe({ type: 'largest-contentful-paint', buffered: true });
  // Settled by the first thing done, or by leaving.
  const settle = () => {
    observer.disconnect();
    if (largest) count('web_vital', 'lcp', largest);
    largest = 0;
  };
  for (const type of ['pointerdown', 'keydown', 'pagehide']) addEventListener(type, settle, { once: true, capture: true });
}

function countError(name) {
  if (errors >= MOST_ERRORS) return;
  errors += 1;
  count('js_error', name);
}

function follow() {
  const [navigation] = performance.getEntriesByType('navigation');
  const isNew = sessionStorage.getItem(SESSION_KEY) === null;
  sessionStorage.setItem(SESSION_KEY, '1');
  if (isNew) countSession();
  count('page_view', sourceOfVisit(isNew, navigation));
  if (tab) count('tab_view');
  countSpeed(navigation);

  for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel', 'touchstart']) {
    addEventListener(type, () => { lastSign = Date.now(); }, { passive: true, capture: true });
  }
  addEventListener('click', ({ target }) => {
    const zone = target.closest?.('a[href]')?.closest('[data-navigation]');
    if (zone) cameFrom(zone.dataset.navigation);
  }, { capture: true });
  // Leaving for another of our pages isn't leaving the dashboard.
  window.navigation?.addEventListener('navigate', ({ destination, navigationType }) => {
    staysHere = navigationType !== 'reload' && new URL(destination.url).origin === location.origin;
  });
  document.addEventListener('htmx:pushedIntoHistory', () => {
    const now = openTab();
    if (now === tab) return;
    tab = now;
    if (tab) count('tab_view');
  });

  const sentAt = new WeakMap();
  document.addEventListener('htmx:beforeSend', ({ detail: { xhr } }) => sentAt.set(xhr, performance.now()));
  document.addEventListener('htmx:afterRequest', ({ detail: { xhr, requestConfig } }) => {
    if (ASKED_ALONE.test(requestConfig.path)) return;
    countAnswer({ method: requestConfig.verb.toUpperCase(), status: xhr.status, ms: performance.now() - (sentAt.get(xhr) ?? performance.now()) });
  });
  document.addEventListener('kotbo:answered', ({ detail }) => countAnswer(detail));
  document.addEventListener('kotbo:counts', ({ detail: { event, dimension } }) => {
    count(event, dimension);
    if (event === 'palette' && dimension.startsWith('select:')) cameFrom('palette');
  });

  addEventListener('error', ({ error }) => countError(error?.name ?? 'error'));
  addEventListener('unhandledrejection', ({ reason }) => countError(`unhandled_${reason?.name ?? 'rejection'}`));

  setInterval(tick, TICK);
  setInterval(sendCounters, SEND_EVERY);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') sendCounters();
    else lastTick = Date.now();
  });
  addEventListener('pagehide', () => {
    if (!staysHere) count('page_exit');
    sendCounters();
  });
}

if (counted) follow();
