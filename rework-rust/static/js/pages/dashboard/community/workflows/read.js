// A reading from the server, for the scripts of the automations: `send` always
// sends a body, which a GET may not have. Throws as `send` does.
export async function read(url) {
  const response = await fetch(url, { headers: { Accept: 'application/json' } });
  const answer = await response.json().catch(() => null);
  if (!response.ok) throw Object.assign(new Error(`GET ${url}: ${response.status}`), { reason: answer?.error });
  return answer;
}
