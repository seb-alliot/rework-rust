// Settings saved elsewhere meanwhile: those of the page take their place, unless they
// are being edited here, as in the Svelte dashboard.
//   <div data-page-part data-changes-with="reputation_updated">   why they may have changed
//     <form data-guards data-settings-version="…">                 the settings
// The page changes alone, as after a save, without being opened again. `live_parts.js`
// listens to the server: `live_updates.js` hands on what is said as `kotbo:said`.
import { guardNew, isEdited } from 'kotbo/actions';
import { applyComputedStyles } from 'kotbo/styles';

const PAGE = '[data-page-part][data-changes-with]';
const SOON = 300;
const RETRY = 5000;
const settingsIn = (content) => content.querySelector('form[data-settings-version]');
/** A window is open, which the new page would close. */
const isOpen = (page) => Boolean(page.querySelector('dialog[open], :popover-open'));
let timer;
let turn = 0;

function follow(wait) {
  clearTimeout(timer);
  timer = setTimeout(update, wait);
}

async function update() {
  const now = ++turn;
  const page = document.querySelector(PAGE);
  const settings = page && settingsIn(page);
  if (!settings || isEdited(settings)) return;
  if (isOpen(page)) {
    follow(RETRY);
    return;
  }
  const response = await fetch(location.href).catch(() => null);
  if (!response?.ok) return;
  const content = new DOMParser().parseFromString(await response.text(), 'text/html');
  const fresh = content.getElementById(page.id);
  const saved = fresh && settingsIn(fresh);
  if (now !== turn || !saved || !page.isConnected || !settings.isConnected || isEdited(settings) || isOpen(page)) return;
  if (saved.dataset.settingsVersion === settings.dataset.settingsVersion) return;
  const { id } = page.contains(document.activeElement) ? document.activeElement : {};
  page.replaceWith(fresh);
  guardNew(fresh);
  applyComputedStyles(fresh);
  if (id) document.getElementById(id)?.focus({ preventScroll: true });
  fresh.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
  fresh.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
}

document.addEventListener('kotbo:said', ({ detail: { type, reason } }) => {
  if (type === 'dashboard_state_changed' && reason === document.querySelector(PAGE)?.dataset.changesWith) follow(SOON);
});
