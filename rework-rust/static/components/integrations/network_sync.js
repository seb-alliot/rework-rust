// `components/integrations/network_sync.html`: a server stays unfolded when the page is
// drawn again, and a switch that was refused goes back to what is saved.
let unfolded = [];
document.addEventListener('htmx:beforeSwap', ({ detail }) => {
  const open = detail.target.querySelectorAll('.network-sync[open]');
  if (detail.shouldSwap && open.length) unfolded = [...open].map(({ id }) => id);
});
document.addEventListener('htmx:afterSwap', () => {
  for (const id of unfolded) document.getElementById(id)?.setAttribute('open', '');
  unfolded = [];
});
document.addEventListener('htmx:responseError', ({ target }) => {
  if (target.matches?.('.network-sync form')) target.reset();
});
