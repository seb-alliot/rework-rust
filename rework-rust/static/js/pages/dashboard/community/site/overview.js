// The overview of the site: copies its address.
const page = document.querySelector('[data-site]');

page.addEventListener('click', async (event) => {
  const copies = event.target.closest('[data-copies]');
  if (!copies) return;
  await navigator.clipboard?.writeText(copies.dataset.copies);
  alert(page.dataset.copied);
});
