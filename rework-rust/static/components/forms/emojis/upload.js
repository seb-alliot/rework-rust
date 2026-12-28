// « Ajouter un emoji » in the panel of `emojis.js`: an image picked or dropped becomes an
// emoji of the server. It is read here, for its preview and to be sent in base64.
import { send } from 'kotbo/send';

const IMAGES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

/** What Discord accepts: letters, digits and underscores. */
const nameFor = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').replace(/\W/g, '_').replace(/_+/g, '_').replace(/^_|_$/g, '').slice(0, 32);

const readImage = (file) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(reader.result);
  reader.onerror = () => reject(reader.error);
  reader.readAsDataURL(file);
});

/** Gives what opens and closes this part of `panel`. `added` takes the server's answer. */
export function prepareUpload(panel, text, added) {
  const { serverEmojis: address, heaviest } = panel.dataset;
  const part = (name) => panel.querySelector(`[data-part="${name}"]`);
  // What is sent of it: its `type`, and its `data`.
  let image;

  function show(isOpen) {
    part('browse').hidden = isOpen;
    part('upload').hidden = !isOpen;
    if (isOpen) part('file').focus();
  }

  async function takeImage(file) {
    if (!file) return;
    const refusal = !IMAGES.includes(file.type) ? text.d1_emoji_upload_bad_format : file.size > heaviest ? text.too_heavy : '';
    part('refusal').textContent = refusal;
    if (refusal) return;
    // Not a `blob:` address, which the security policy refuses.
    const read = await readImage(file).catch(() => null);
    if (!read) {
      part('refusal').textContent = text.d1_emoji_upload_failed;
      return;
    }
    image = { type: file.type, data: read.split(',')[1] };
    part('image').src = read;
    part('image').hidden = false;
    part('new-name').value = nameFor(file.name.replace(/\.[^.]+$/, ''));
    part('uploads').disabled = false;
  }

  async function upload() {
    part('uploads').disabled = true;
    try {
      const answer = await send('POST', address, { name: nameFor(part('new-name').value), mimeType: image.type, data: image.data });
      part('upload').reset();
      part('image').hidden = true;
      image = undefined;
      show(false);
      added(answer);
    } catch ({ reason }) {
      part('refusal').textContent = typeof reason === 'string' ? reason : text.d1_emoji_upload_failed;
      part('uploads').disabled = false;
    }
  }

  part('opens-upload').addEventListener('click', () => show(true));
  part('closes-upload').addEventListener('click', () => show(false));
  part('file').addEventListener('change', ({ target }) => takeImage(target.files[0]));
  part('new-name').addEventListener('change', ({ target }) => { target.value = nameFor(target.value); });
  for (const type of ['dragover', 'dragleave', 'drop']) {
    part('drop').addEventListener(type, (event) => {
      event.preventDefault();
      event.currentTarget.toggleAttribute('data-over', type === 'dragover');
      if (type === 'drop') takeImage(event.dataTransfer.files[0]);
    });
  }
  part('upload').addEventListener('submit', (event) => {
    event.preventDefault();
    upload();
  });
  return show;
}
