// The site: copies its address, or what a vote site asks for.
import { notices } from 'kotbo/notices';

document.addEventListener('click', async ({ target }) => {
  const copies = target.closest('[data-site] [data-copies]');
  if (!copies) return;
  await navigator.clipboard?.writeText(copies.dataset.copies);
  notices.success(document.querySelector('[data-site]').dataset.copied);
});
