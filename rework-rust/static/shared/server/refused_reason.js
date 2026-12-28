/** What the server said of a refusal in the answer `xhr` of htmx; empty when it didn't. */
export function reasonIn(xhr) {
  try {
    const { error } = JSON.parse(xhr.responseText);
    return typeof error === 'string' ? error : '';
  } catch {
    return '';
  }
}
