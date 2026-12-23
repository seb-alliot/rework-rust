// The clans of a server: `components/clans/clan_list.html`.
//   [data-task]        a task of the bot runs: the parts are read again every few
//                      seconds until it is over
//   [data-keeps-open]  a window a click around doesn't close: what is written in
//                      it would be lost
//   [data-tells]       a button that only says why it can't do anything
import { show } from 'kotbo/live-parts';
import { notices } from 'kotbo/notices';

const EVERY = 5000;

document.addEventListener('click', (event) => {
  const { target } = event;
  // Before `modal.js`, which closes a window clicked around.
  if (target.matches('[data-keeps-open] dialog.modal')) event.stopPropagation();
  const told = target.closest('[data-tells]');
  if (told) notices.error(told.dataset.tells);
}, true);

setInterval(() => {
  if (document.hidden || !document.querySelector('[data-task]')) return;
  const isBusy = document.querySelector('dialog[open]') || document.activeElement?.matches('[data-live-part] :is(input, select, textarea)');
  if (!isBusy) show(location.href, { isAsked: false });
}, EVERY);
