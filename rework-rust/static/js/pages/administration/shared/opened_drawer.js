// What a list of the console opens beside it, which `?open=` names:
//   <dialog class="modal drawer"><div id="…" data-live-part="">what the server put
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';

onPage('dialog.drawer:has([data-live-part])', (drawer, signal) => {
  const { id } = drawer.querySelector('[data-live-part]');

  function openOrClose() {
    const isFilled = Boolean(document.getElementById(id).firstElementChild);
    if (isFilled && !drawer.open) drawer.showModal();
    else if (!isFilled && drawer.open) drawer.close();
  }

  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (target.id === id) openOrClose();
  }, { signal });

  drawer.addEventListener('close', () => {
    const address = new URL(location.href);
    if (!address.searchParams.has('open')) return;
    address.searchParams.delete('open');
    history.replaceState(null, '', address);
    // A new one, for the same line to be opened again.
    const panel = document.getElementById(id);
    panel.replaceWith(panel.cloneNode(false));
    // Drops what is being read for what was just closed: it would open again.
    show(location.href, { isAsked: false });
  });

  openOrClose();
});
