// The inbox: opening a notification reads it, and more of them load under the
// others. Its other buttons are declared for `js/shared/declared_actions.js`.
import { send } from 'kotbo/send';

/** Adds the next page's rows under these ones. */
async function loadMore(link) {
  if (link.ariaBusy) return;
  link.ariaBusy = 'true';
  try {
    const response = await fetch(link.href);
    const page = new DOMParser().parseFromString(await response.text(), 'text/html');
    const rows = page.querySelectorAll('[data-notification]');
    // Signed out, or everything deleted meanwhile: the page itself says it.
    if (!rows.length) throw new Error('no row');
    document.getElementById('inbox').append(...rows);
    const next = page.querySelector('[data-loads-more]');
    if (next) link.href = next.getAttribute('href');
    else link.parentElement.remove();
  } catch {
    location.assign(link.href);
  } finally {
    link.ariaBusy = null;
  }
}

document.addEventListener('click', (event) => {
  const link = event.target.closest('a');
  if (link?.matches('[data-opens-notification]')) {
    // The page it opens doesn't wait: `send` outlives this one.
    const { notification } = link.closest('[data-notification]').dataset;
    send('PATCH', `/api/dashboard/notifications/${notification}`, { read: true }).catch(() => {});
  } else if (link?.matches('[data-loads-more]')) {
    event.preventDefault();
    loadMore(link);
  }
});
