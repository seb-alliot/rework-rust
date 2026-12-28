// A read of the server, as `send` writes to it. What comes back is given ready to use:
// `json` (the usual one), `page` (a document, to take a part of it by its id), `part`
// (the nodes of a piece of a page), `text`, or `file` (with the name the server gave it).
// Throws when it is refused, as `send` does; `isElsewhere` in the error says that the
// server sent another page instead, such as that of the sign-in.
import { refused } from 'kotbo/send';

const nameOf = (response) => response.headers.get('Content-Disposition')?.match(/filename="?([^"]+)"?/)?.[1] ?? '';

const KINDS = {
  json: (response) => response.json(),
  text: (response) => response.text(),
  page: async (response) => new DOMParser().parseFromString(await response.text(), 'text/html'),
  async part(response) {
    const drawn = document.createElement('template');
    // Written by our own server.
    drawn.innerHTML = await response.text();
    return drawn.content;
  },
  async file(response) {
    const content = await response.blob();
    return new File([content], nameOf(response), { type: content.type });
  },
};

const isPage = (response) => response.headers.get('Content-Type')?.includes('text/html') ?? false;

/** `asked` goes to `fetch`: a `signal` gives the read up (the one of `onPage`, or
 * `AbortSignal.timeout(…)`), `headers`, `cache`. */
export async function read(address, { as = 'json', ...asked } = {}) {
  const response = await fetch(address, asked);
  if (!response.ok) throw refused('GET', address, response, await response.json().catch(() => null));
  if (response.redirected && isPage(response)) throw Object.assign(refused('GET', address, response), { isElsewhere: true });
  return KINDS[as](response);
}

/** The same, `null` when it is refused or can't be reached: for what a page does without. */
export const readOrNull = (address, options) => read(address, options).catch(() => null);
