// What the server answered to a script, however it was asked: by htmx, by
// `send_to_server.js` or by `fetch`. Read by `page_usage.js` and `error_tracking.js`.

/** Refusals a page already explains: a module turned off, a section closed to the
 * member, an instance blocked. As `SILENT_REFUSAL_CODES` of `lib/api/client.ts`. */
const EXPECTED = new Set(['module_disabled', 'feature_denied', 'instance_blocked']);

/** The code of an expected refusal; nothing for anything else. */
export const refusalOf = (status, code) => (status === 403 && EXPECTED.has(code) ? code : undefined);

/** The kind of a failure: `kind` when nothing was answered. */
export function failureOf(status, kind) {
  const known = { 401: 'unauthorized', 403: 'forbidden', 404: 'not_found', 408: 'timeout', 409: 'conflict', 429: 'rate_limited', 502: 'unavailable', 503: 'unavailable', 504: 'unavailable' };
  return kind ?? known[status] ?? (status >= 500 ? 'server' : 'client');
}

export const isDone = (status) => status >= 200 && status < 400;

function codeIn(xhr) {
  if (xhr.status !== 403) return undefined;
  try {
    return JSON.parse(xhr.responseText)?.code;
  } catch {
    return undefined;
  }
}

// ---- the calls to `fetch`

/** What the client of the Svelte dashboard called (`performRequest` of `lib/api/client.ts`),
 * and the pages of a server, which stand for its reads. Neither files, nor the public
 * API, nor the session, nor what the frame of the page asks by itself. */
const FOLLOWED = [
  /^\/api\/dashboard\/(?!(?:telemetry|users)(?:\/|$))/,
  /^\/api\/(?:activity-roles|site-admin|shop-admin|user\/wrapped|admin\/wrapped|admin\/wrapped-announce)(?:\/|$)/,
  /^\/dashboard\/\d+(?!\/(?:palette|phone-sheets)(?:\/|$))(?:\/|$)/,
];

/** The page being left drops what it asked. */
let isLeaving = false;
addEventListener('pagehide', () => { isLeaving = true; });
addEventListener('pageshow', () => { isLeaving = false; });

const tell = (detail) => document.dispatchEvent(new CustomEvent('kotbo:answered', { detail }));

/** `csrf.js` of Runique reads the page again before a form is sent, for its token. */
const isForToken = (url, method) => window.event?.type === 'submit' && method === 'GET' && url.href === location.href;

/** Nothing for what isn't an address: `fetch` says so itself. */
function addressOf(input) {
  try {
    return new URL(input, location.href);
  } catch {
    return null;
  }
}

/** The address of a call to follow, else nothing. */
function followed(input, init, method) {
  if (init?.isTold) return undefined;
  const url = addressOf(input instanceof Request ? input.url : input);
  const isOurs = url?.origin === location.origin && FOLLOWED.some((path) => path.test(url.pathname));
  return isOurs && !isForToken(url, method) ? url.pathname : undefined;
}

async function tellAnswer(call, response) {
  // Sent to another page, such as that of the sign-in: this isn't its answer.
  if (response.redirected) return;
  const said = response.status === 403 ? await response.json().catch(() => null) : null;
  tell({ ...call, status: response.status, code: said?.code });
}

// `csrf.js` replaces `fetch` too. Whichever comes first, each calls the one it found, with
// all it was given: the token is added, and the call is told once.
const { fetch: ask } = window;
window.fetch = async (input, init) => {
  const method = (init?.method ?? (input instanceof Request ? input.method : 'GET')).toUpperCase();
  const path = followed(input, init, method);
  if (path === undefined) return ask(input, init);
  const startedAt = performance.now();
  const callOf = () => ({ method, path, ms: performance.now() - startedAt });
  let response;
  try {
    response = await ask(input, init);
  } catch (error) {
    // Given up by the page: not a failure.
    if (error?.name !== 'AbortError') tell({ ...callOf(), status: 0, kind: error?.name === 'TimeoutError' ? 'timeout' : 'offline', error });
    throw error;
  }
  // The caller reads the answer, this its copy, and only to know why it is refused.
  tellAnswer(callOf(), response.status === 403 ? response.clone() : response);
  return response;
};

/** Gives `listener` each answer: `{ method, path, status, ms, code, kind, error }`. Without
 * one, `status` is 0 and `kind` says why; `error` is what the caller is thrown. What the page
 * gave up itself, such as a search typed again, isn't an answer. */
export function onAnswers(listener) {
  const sentAt = new WeakMap();
  const hear = (answer) => { if (answer.status || !isLeaving) listener(answer); };
  const told = ({ xhr, requestConfig }, kind) => hear({
    method: requestConfig.verb.toUpperCase(),
    path: requestConfig.path,
    status: xhr.status,
    ms: performance.now() - (sentAt.get(xhr) ?? performance.now()),
    code: codeIn(xhr),
    kind,
  });
  document.addEventListener('htmx:beforeSend', ({ detail: { xhr } }) => sentAt.set(xhr, performance.now()));
  document.addEventListener('htmx:afterRequest', ({ detail }) => { if (detail.xhr.status) told(detail); });
  document.addEventListener('htmx:sendError', ({ detail }) => told(detail, 'offline'));
  document.addEventListener('htmx:timeout', ({ detail }) => told(detail, 'timeout'));
  document.addEventListener('kotbo:answered', ({ detail }) => hear(detail));
}
