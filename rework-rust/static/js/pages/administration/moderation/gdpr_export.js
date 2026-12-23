// `/admin/gdpr` (`pages/administration/gdpr_export.html`): the archive is written
// by the bot while its button waits, and a refusal is told instead of downloaded.
import { notices } from 'kotbo/notices';

async function download({ downloads, file, says, failed }) {
  const response = await fetch(downloads, { headers: { Accept: 'application/zip' } });
  if (!response.ok) {
    const answer = await response.json().catch(() => null);
    throw new Error(answer?.error || failed);
  }
  const named = response.headers.get('Content-Disposition')?.match(/filename="?([^"]+)"?/)?.[1];
  const address = URL.createObjectURL(await response.blob());
  Object.assign(document.createElement('a'), { href: address, download: named ?? file }).click();
  URL.revokeObjectURL(address);
  notices.success(says);
}

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-downloads]');
  if (!button) return;
  button.disabled = true;
  button.setAttribute('aria-busy', 'true');
  try {
    await download(button.dataset);
  } catch ({ name, message }) {
    // What the network says isn't in the language of the page.
    notices.error(name === 'TypeError' ? button.dataset.failed : message);
  }
  button.disabled = false;
  button.removeAttribute('aria-busy');
});
