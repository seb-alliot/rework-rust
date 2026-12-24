// The inbox: opening a notification reads it. The page it opens doesn't wait: `send`
// outlives this one. The other buttons send the form of the page.
import { send } from 'kotbo/send';

document.addEventListener('click', ({ target }) => {
  const link = target.closest('a[data-opens-notification]');
  if (!link) return;
  const { notification } = link.closest('[data-notification]').dataset;
  send('PATCH', `/api/dashboard/notifications/${notification}`, { read: true }).catch(() => {});
});
