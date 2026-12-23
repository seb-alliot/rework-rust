// Panels that all come with the page, one shown at a time:
//   <nav data-shows-panels="view"> its links have `?view=…` in their address
//   <div data-panel="view:setup">  shown by the one with `?view=setup`
// The address of the page follows. A link to a panel the page doesn't have opens
// as usual. The other links of the page keep what is shown.
//   <button data-shows-all data-other="…">
//                                  shows the `[data-beyond]` beside it, or hides
//                                  them again; `data-other` is what it says then
const panelsOf = (name) => [...document.querySelectorAll('[data-panel]')].filter(({ dataset }) => dataset.panel.startsWith(`${name}:`));

function pick(name, value) {
  for (const panel of panelsOf(name)) panel.hidden = panel.dataset.panel !== `${name}:${value}`;
  const address = new URL(location.href);
  address.searchParams.set(name, value);
  history.replaceState(null, '', address);
  for (const link of document.querySelectorAll('a[href]')) {
    const url = new URL(link.href);
    if (url.origin !== location.origin || url.pathname !== location.pathname) continue;
    if (link.closest('[data-shows-panels]')?.dataset.showsPanels === name) {
      if (url.searchParams.get(name) === value) link.setAttribute('aria-current', 'true');
      else link.removeAttribute('aria-current');
    } else if (url.searchParams.has(name)) {
      url.searchParams.set(name, value);
      link.href = url.search;
    }
  }
}

// Before `live_parts.js`, which would read the page again.
document.addEventListener('click', (event) => {
  const { target } = event;
  const more = target.closest('[data-shows-all]');
  if (more) {
    const isOpen = more.getAttribute('aria-expanded') === 'true';
    for (const beyond of more.parentElement.querySelectorAll('[data-beyond]')) beyond.hidden = isOpen;
    more.setAttribute('aria-expanded', String(!isOpen));
    [more.textContent, more.dataset.other] = [more.dataset.other, more.textContent];
    return;
  }
  const link = target.closest('[data-shows-panels] a[href]');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const name = link.closest('[data-shows-panels]').dataset.showsPanels;
  const value = new URL(link.href).searchParams.get(name);
  if (!panelsOf(name).some(({ dataset }) => dataset.panel === `${name}:${value}`)) return;
  event.preventDefault();
  event.stopPropagation();
  pick(name, value);
}, { capture: true });
