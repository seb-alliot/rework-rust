// The site's library of images, as `AssetPicker.svelte`: send some (button or
// drop), pick one already there, remove one. The server encodes them as WebP.
// The button that opens the library says what the image is for, and the page
// hears `kotbo:image-picked` with `{for, url}`.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const library = document.querySelector('[data-images]');
const dialog = library.closest('dialog');
const drop = library.querySelector('[data-drop]');
const input = drop.querySelector('input[type="file"]');
const list = library.querySelector('.st-images');
const site = document.querySelector('[data-site]');
const reasons = JSON.parse(site.dataset.reasons);

let pickedFor = null;

document.addEventListener('click', ({ target }) => {
  const opener = target.closest('[data-picks-for]');
  if (opener) pickedFor = opener.dataset.picksFor;
});

const refusal = ({ reason, code, params }) => (reasons[code] ?? reasons[reason] ?? site.dataset.failed).replace('{detail}', params?.detail ?? '?');

function pick(url) {
  document.dispatchEvent(new CustomEvent('kotbo:image-picked', { detail: { for: pickedFor, url } }));
  dialog.close();
}

function weightOf(bytes) {
  return bytes > 1024 * 1024 ? `${(bytes / 1024 / 1024).toFixed(1)} Mo` : `${Math.round(bytes / 1024)} Ko`;
}

function show(asset) {
  list.querySelector(`[data-image="${CSS.escape(asset.id)}"]`)?.remove();
  const item = library.querySelector('template').content.firstElementChild.cloneNode(true);
  item.dataset.image = asset.id;
  item.querySelector('.st-image').dataset.url = asset.url;
  item.querySelector('img').src = asset.url;
  const weight = weightOf(asset.sizeBytes);
  item.querySelector('.st-image__said').textContent = asset.width && asset.height ? `${asset.width}×${asset.height} · ${weight}` : weight;
  list.prepend(item);
  library.querySelector('[data-images-empty]').hidden = true;
}

/** The browser sets the boundary of the multipart body itself. */
async function sendOne(file) {
  const body = new FormData();
  body.append('file', file);
  const token = document.querySelector('input[name="csrf_token"]')?.value ?? '';
  const response = await fetch(library.dataset.api, { method: 'POST', headers: { 'X-CSRF-Token': token }, body });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok || !answer.asset) throw { reason: answer.error, code: answer.code, params: answer.params ?? (answer.detail === undefined ? undefined : { detail: answer.detail }) };
  return answer.asset;
}

async function upload(files) {
  const images = [...files].filter((file) => file.type.startsWith('image/'));
  if (!images.length) return;
  const buttons = library.querySelectorAll('[data-uploads]');
  for (const button of buttons) button.disabled = true;
  try {
    for (const file of images) {
      const asset = await sendOne(file);
      show(asset);
      // A single image sent is the one wanted.
      if (images.length === 1) pick(asset.url);
    }
  } catch (error) {
    notices.error(refusal(error));
  } finally {
    for (const button of buttons) button.disabled = false;
  }
}

library.addEventListener('click', async ({ target }) => {
  if (target.closest('[data-uploads]')) return input.click();
  const item = target.closest('[data-image]');
  if (!item) return;
  if (target.closest('[data-removes]')) {
    try {
      await send('DELETE', `${library.dataset.api}/${encodeURIComponent(item.dataset.image)}`);
      item.remove();
      library.querySelector('[data-images-empty]').hidden = list.children.length > 0;
    } catch (error) {
      notices.error(refusal(error));
    }
  } else if (target.closest('.st-image')) pick(target.closest('.st-image').dataset.url);
});

input.addEventListener('change', () => {
  upload(input.files);
  input.value = '';
});

drop.addEventListener('dragover', (event) => {
  event.preventDefault();
  drop.classList.add('is-dragging');
});
drop.addEventListener('dragleave', () => drop.classList.remove('is-dragging'));
drop.addEventListener('drop', (event) => {
  event.preventDefault();
  drop.classList.remove('is-dragging');
  if (event.dataTransfer?.files) upload(event.dataTransfer.files);
});
