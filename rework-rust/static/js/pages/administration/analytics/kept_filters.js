// The period and the comparison follow from one view of the statistics to the
// next: they are put in the links of the views as one is about to be opened.
const KEPT = ['period', 'compare'];

function carry({ target }) {
  const link = target.closest?.('.console-views a[href^="/admin/analytics"]');
  if (!link) return;
  const asked = new URL(location.href).searchParams;
  const address = new URL(link.href);
  for (const name of KEPT) {
    if (asked.has(name)) address.searchParams.set(name, asked.get(name));
    else address.searchParams.delete(name);
  }
  link.setAttribute('href', address.pathname + address.search);
}

// `pointerdown` for a new tab too, `focusin` for the keyboard.
document.addEventListener('pointerdown', carry);
document.addEventListener('focusin', carry);
document.addEventListener('click', carry, { capture: true });
