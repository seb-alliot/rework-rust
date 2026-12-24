// The site's library of images, as `AssetPicker.svelte`: send some (button or drop),
// pick one already there. The server encodes them as WebP; htmx then draws the library
// again, and removes from it. The button that opens it says what the image is for, and
// the page hears `kotbo:image-picked` with `{for, url}`.
import { notices } from 'kotbo/notices';

const libraryOf = (target) => target.closest?.('[data-images]');

let pickedFor = null;

/** Why an image was refused, in the words of the page. */
function refusal({ reason, code, params }) {
  const { reasons, failed } = document.querySelector('[data-site]').dataset;
  const known = JSON.parse(reasons);
  return (known[code] ?? known[reason] ?? failed).replace('{detail}', params?.detail ?? '?');
}

function pick(library, url) {
  document.dispatchEvent(new CustomEvent('kotbo:image-picked', { detail: { for: pickedFor, url } }));
  library.closest('dialog').close();
}

/** The browser sets the boundary of the multipart body itself. */
async function sendOne(library, file) {
  const body = new FormData();
  body.append('file', file);
  const token = document.querySelector('input[name="csrf_token"]')?.value ?? '';
  const response = await fetch(library.dataset.api, { method: 'POST', headers: { 'X-CSRF-Token': token }, body });
  const answer = await response.json().catch(() => ({}));
  if (!response.ok || !answer.asset) throw { reason: answer.error, code: answer.code, params: answer.params ?? (answer.detail === undefined ? undefined : { detail: answer.detail }) };
  return answer.asset;
}

async function upload(library, files) {
  const images = [...files].filter((file) => file.type.startsWith('image/'));
  if (!images.length) return;
  const setBusy = (isBusy) => { for (const button of library.querySelectorAll('[data-uploads]')) button.disabled = isBusy; };
  setBusy(true);
  try {
    for (const file of images) {
      const asset = await sendOne(library, file);
      window.htmx.trigger(library.querySelector('#st-image-list'), 'kotbo:image-sent');
      // A single image sent is the one wanted.
      if (images.length === 1) pick(library, asset.url);
    }
  } catch (error) {
    notices.error(refusal(error));
  } finally {
    setBusy(false);
  }
}

document.addEventListener('click', ({ target }) => {
  const opener = target.closest('[data-picks-for]');
  if (opener) pickedFor = opener.dataset.picksFor;
  const library = libraryOf(target);
  if (!library) return;
  if (target.closest('[data-uploads]')) library.querySelector('input[type="file"]').click();
  else if (target.closest('.st-image')) pick(library, target.closest('.st-image').dataset.url);
});

document.addEventListener('change', ({ target }) => {
  const library = libraryOf(target);
  if (!library || target.type !== 'file') return;
  upload(library, target.files);
  target.value = '';
});

const dropOf = (target) => target.closest?.('[data-images] [data-drop]');
document.addEventListener('dragover', (event) => {
  const drop = dropOf(event.target);
  if (!drop) return;
  event.preventDefault();
  drop.classList.add('is-dragging');
});
document.addEventListener('dragleave', ({ target }) => dropOf(target)?.classList.remove('is-dragging'));
document.addEventListener('drop', (event) => {
  const drop = dropOf(event.target);
  if (!drop) return;
  event.preventDefault();
  drop.classList.remove('is-dragging');
  if (event.dataTransfer?.files) upload(libraryOf(drop), event.dataTransfer.files);
});
