// `/admin/gdpr` (`pages/administration/gdpr_export.html`): the archive is written
// by the bot while its button waits, and a refusal is told instead of downloaded.
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';
import { saveFile } from 'kotbo/save-file';

async function download({ downloads, file, says }) {
  const archive = await read(downloads, { as: 'file' });
  saveFile(archive.name || file, archive);
  notices.success(says);
}

document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-downloads]');
  if (!button) return;
  button.disabled = true;
  button.setAttribute('aria-busy', 'true');
  try {
    await download(button.dataset);
  } catch ({ reason }) {
    notices.error(reason || button.dataset.failed);
  }
  button.disabled = false;
  button.removeAttribute('aria-busy');
});
