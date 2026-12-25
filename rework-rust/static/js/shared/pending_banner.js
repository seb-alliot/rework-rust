// The banner made on `/banners`, on its way to the embed builder: kept in this browser
// between the two pages. Its image is too large for `sessionStorage`.
const STORE = 'pending-banner';
const KEY = 'banner';
// One left longer ago isn't expected any more.
const KEPT_FOR = 60_000;

const done = (request) => new Promise((resolve, reject) => {
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

async function inStore(work) {
  const opening = indexedDB.open('kotbo', 1);
  opening.onupgradeneeded = () => opening.result.createObjectStore(STORE);
  const base = await done(opening);
  try {
    const change = base.transaction(STORE, 'readwrite');
    const written = new Promise((resolve, reject) => {
      change.oncomplete = resolve;
      change.onabort = () => reject(change.error);
    });
    const result = work(change.objectStore(STORE));
    await written;
    return result.result;
  } finally {
    base.close();
  }
}

/** `address`: its image, `data:image/png;…`. */
export const keepBanner = (guild, address) => inStore((store) => store.put({ guild, address, at: Date.now() }, KEY));

/** The one waiting for the server `guild`, or nothing; it waits no longer. */
export async function takeBanner(guild) {
  try {
    const kept = await inStore((store) => {
      const reading = store.get(KEY);
      store.delete(KEY);
      return reading;
    });
    return kept?.guild === guild && Date.now() - kept.at < KEPT_FOR ? kept.address : '';
  } catch {
    // Nothing can be kept in this browser.
    return '';
  }
}
