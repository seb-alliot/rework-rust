// Pins pages to the menu, and opens it as a drawer on a small screen.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const sidebar = document.getElementById('sidebar');
const opener = document.querySelector('[data-opens-sidebar]');

function openSidebar(open) {
  if (sidebar.classList.contains('sidebar--open') === open) return;
  sidebar.classList.toggle('sidebar--open', open);
  opener.setAttribute('aria-expanded', String(open));
  (open ? sidebar.querySelector('.sidebar__close') : opener).focus();
}

/** The pinned pages stay in the order they were pinned: the page shows it once
 * reloaded. */
async function togglePin(button) {
  const path = button.dataset.pins;
  const pinned = JSON.parse(sidebar.dataset.pinned);
  const next = pinned.includes(path) ? pinned.filter((other) => other !== path) : [...pinned, path];
  try {
    await send('PATCH', `/api/dashboard/guilds/${document.body.dataset.guild}/settings`, { sidebarFavorites: next });
    location.reload();
  } catch {
    notices.error(document.body.dataset.saveFailed);
  }
}

document.addEventListener('click', (event) => {
  const pin = event.target.closest('[data-pins]');
  if (pin) togglePin(pin);
  else if (event.target.closest('[data-opens-sidebar]')) openSidebar(true);
  else if (event.target.closest('[data-closes-sidebar]')) openSidebar(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') openSidebar(false);
});
