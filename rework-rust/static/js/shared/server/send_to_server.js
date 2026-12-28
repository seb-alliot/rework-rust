// A write to the server with the page's CSRF token (`{% csrf %}`): `body` as JSON,
// or as it is when it is a `FormData`, for files. Throws when
// it is refused, the reason given by the server in `error.reason`, with its
// `code` and its `params` if any (a `detail` beside them is read as `{detail}`);
// the JSON answered otherwise, if any.
const LARGEST_KEPT = 60_000;

/** The error of an answer the server refused, for `send` and `read`. */
export const refused = (method, url, { status }, answer) => Object.assign(new Error(`${method} ${url}: ${status}`), {
  status,
  reason: answer?.error,
  explained: answer?.message,
  code: answer?.code,
  params: answer?.params ?? (answer?.detail === undefined ? undefined : { detail: answer.detail }),
});

export async function send(method, url, body) {
  const isForm = body instanceof FormData;
  const content = isForm ? body : JSON.stringify(body ?? {});
  const token = document.querySelector('input[name="csrf_token"]')?.value ?? '';
  const startedAt = performance.now();
  // Counted by `page_usage.js`, told to Sentry by `error_tracking.js`.
  const tell = (detail) => document.dispatchEvent(new CustomEvent('kotbo:answered', { detail: { method, path: url, ms: performance.now() - startedAt, ...detail } }));
  const response = await fetch(url, {
    method,
    // Of a form, the browser writes the type itself, with its boundary.
    headers: { ...(!isForm && { 'Content-Type': 'application/json' }), 'X-CSRF-Token': token },
    body: content,
    // Goes through even when the page is left meanwhile; browsers refuse it for
    // a large body.
    keepalive: !isForm && new Blob([content]).size < LARGEST_KEPT,
    // Read by `api_answers.js`, which follows the other calls: this one is told below.
    isTold: true,
  }).catch((error) => {
    tell({ status: 0, kind: 'offline', error });
    throw error;
  });
  // Said by the banner of the dashboard: `bot_state.js`.
  if (response.headers.has('X-Kotbo-Bot')) document.dispatchEvent(new Event('kotbo:bot-silent'));
  const answer = await response.json().catch(() => null);
  if (!response.ok) {
    const error = refused(method, url, response, answer);
    tell({ status: response.status, code: answer?.code, error });
    throw error;
  }
  tell({ status: response.status });
  return answer;
}
