// A write to the server with the page's CSRF token (`{% csrf %}`). Throws when
// it is refused, the reason given by the server in `error.reason`, with its
// `code` and its `params` if any (a `detail` beside them is read as `{detail}`);
// the JSON answered otherwise, if any.
const LARGEST_KEPT = 60_000;

export async function send(method, url, body) {
  const content = JSON.stringify(body ?? {});
  const token = document.querySelector('input[name="csrf_token"]')?.value ?? '';
  const response = await fetch(url, {
    method,
    headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': token },
    body: content,
    // Goes through even when the page is left meanwhile; browsers refuse it for
    // a large body.
    keepalive: new Blob([content]).size < LARGEST_KEPT,
  });
  // Said by the banner of the dashboard: `bot_state.js`.
  if (response.headers.has('X-Kotbo-Bot')) document.dispatchEvent(new Event('kotbo:bot-silent'));
  const answer = await response.json().catch(() => null);
  if (!response.ok) {
    throw Object.assign(new Error(`${method} ${url}: ${response.status}`), { reason: answer?.error, explained: answer?.message, code: answer?.code, params: answer?.params ?? (answer?.detail === undefined ? undefined : { detail: answer.detail }) });
  }
  return answer;
}
