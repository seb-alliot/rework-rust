// The overview of the site: copies its address.
import { notices } from 'kotbo/notices';

const page = document.querySelector('[data-site]');

page.addEventListener('click', async (event) => {
  const copies = event.target.closest('[data-copies]');
  if (!copies) return;
  await navigator.clipboard?.writeText(copies.dataset.copies);
  notices.success(page.dataset.copied);
});
