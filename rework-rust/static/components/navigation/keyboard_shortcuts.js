// The shortcuts of the dashboard and their window (`keyboard_shortcuts.html`):
//   G then D, M, C or L, or Ctrl Shift and the letter   a page
//   Ctrl G                                              the servers
//   Ctrl Shift N, or `open-keyboard-shortcuts`          the window
// Ctrl K and `/` are those of `command_palette.js`.
import { openPage } from 'kotbo/show';

const PAGES = { d: '', m: '/members', c: '/management', l: '/activity' };
const NEXT_KEY_MS = 1000;

const shortcuts = document.getElementById('keyboard-shortcuts');
let lastG = 0;

const show = () => { if (!shortcuts.open) shortcuts.showModal(); };
const isTyping = () => document.activeElement?.matches('input, textarea, select, [contenteditable="true"]');

/** Whether `key` leads somewhere. */
function goTo(key) {
  if (!Object.hasOwn(PAGES, key)) return false;
  openPage(`/dashboard/${document.body.dataset.guild}${PAGES[key]}`);
  return true;
}

addEventListener('keydown', (event) => {
  if (event.defaultPrevented || !event.key) return;
  const key = event.key.toLowerCase();
  const isCommand = event.ctrlKey || event.metaKey;
  if (isCommand && key === 'g') {
    event.preventDefault();
    for (const id of ['command-palette', 'feedback']) document.getElementById(id)?.close();
    document.querySelector('[data-opens-servers]').click();
    return;
  }
  if (isTyping()) return;
  if (isCommand) {
    if (!event.shiftKey) return;
    if (key === 'n') show();
    else if (!goTo(key)) return;
    event.preventDefault();
    return;
  }
  if (key === 'g' && !event.shiftKey && !event.altKey) {
    lastG = Date.now();
    return;
  }
  if (Date.now() - lastG < NEXT_KEY_MS && goTo(key)) event.preventDefault();
});
addEventListener('open-keyboard-shortcuts', show);
