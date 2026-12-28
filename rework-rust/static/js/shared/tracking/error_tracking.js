// Tells Sentry of what fails in the browser, as `lib/sentry.ts` of the Svelte dashboard.
// Written in the page only with a DSN (`includes/error_tracking.html`), and loaded once the
// page is there and has nothing else to do. No token and no one's identifier leaves: the
// addresses lose their query and their identifiers, but that of the server.
import { failureOf, isDone, onAnswers, refusalOf } from 'kotbo/api-answers';

const settings = JSON.parse(document.getElementById('error-tracking').dataset.settings);
/** Read when needed: a page may come in the place of another. */
const pageHere = () => JSON.parse(document.body.dataset.countedPage ?? 'null')?.page ?? '';
const guildHere = () => document.body.dataset.guild ?? '';

/** An identifier of Discord, or one of ours: long, with letters and digits. */
const isIdentifier = (part) => part !== guildHere() && (/^\d{15,}$/.test(part) || (part.length >= 20 && /\d/.test(part) && /[a-z]/i.test(part)));

/** What follows is the token of a link: whoever has it opens the page. */
const SHARED = /(\/(?:t|w|track|share|shared|broadcast-media|verify\/\d+)\/)[^\s/"']+/g;

const scrubbed = (text) => text
  .replace(/(\/[^\s?#"']*)[?#][^\s"']*/g, '$1')
  .replace(SHARED, '$1:id')
  .replace(/(?<=(?:^|[^/])\/)[\w.~%=-]+/g, (part) => (isIdentifier(part) ? ':id' : part))
  .replace(/\d{15,}/g, (digits) => (digits === guildHere() ? digits : ':id'));

/** The same for every text `held` has. */
function clean(held) {
  if (typeof held === 'string') return scrubbed(held);
  if (Array.isArray(held)) return held.map(clean);
  if (held?.constructor !== Object) return held;
  return Object.fromEntries(Object.entries(held).map(([name, value]) => [name, clean(value)]));
}

const isExpected = (error) => Boolean(refusalOf(error?.status, error?.code));

function cleanEvent(event, hint) {
  // Thrown by `send`, and caught by nobody.
  if (isExpected(hint?.originalException)) return null;
  for (const name of ['message', 'transaction', 'request', 'breadcrumbs', 'tags', 'extra']) {
    if (event[name] !== undefined) event[name] = clean(event[name]);
  }
  // Their frames keep the addresses of our scripts.
  for (const exception of event.exception?.values ?? []) {
    if (exception.value) exception.value = scrubbed(exception.value);
  }
  return event;
}

/** The route without its server: the same failure on two servers is one. */
const routeOf = (path) => scrubbed(new URL(path, location.href).pathname.replace(/^(\/api)?\/dashboard\/(guilds\/)?\d{15,}(?=\/|$)/, '') || '/');

function capture({ captureException, withScope }, { method, path, status, code, kind, error }) {
  const route = routeOf(path);
  const failure = failureOf(status, kind);
  withScope((scope) => {
    scope.setLevel(status && status < 500 ? 'warning' : 'error');
    scope.setTag('api.kind', failure);
    scope.setTag('api.route', `${method} ${route}`);
    if (status) scope.setTag('api.status', String(status));
    if (code) scope.setTag('api.code', code);
    scope.setFingerprint(['api', failure, method, route]);
    scope.setExtras({ context: pageHere() });
    captureException(error ?? Object.assign(new Error(`${method} ${route}: ${status || failure}`), { name: 'DashboardApiError' }));
  });
}

async function start() {
  const sentry = await import('kotbo/sentry');
  sentry.init({
    dsn: settings.dsn,
    environment: settings.environment,
    release: settings.release ?? undefined,
    tracesSampleRate: settings.traces_sample_rate,
    beforeSend: cleanEvent,
    beforeSendTransaction: cleanEvent,
  });
  onAnswers((answer) => {
    if (!isDone(answer.status) && !refusalOf(answer.status, answer.code)) capture(sentry, answer);
  });
}

function whenIdle() {
  if (typeof requestIdleCallback === 'function') requestIdleCallback(start, { timeout: 2_000 });
  else setTimeout(start, 500);
}
if (document.readyState === 'complete') whenIdle();
else addEventListener('load', whenIdle, { once: true });
