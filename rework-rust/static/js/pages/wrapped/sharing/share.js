// What is shared of a Wrapped: the picture of a slide (`#wrapped-share-slide`)
// or the one of the recap, in three shapes (`#wrapped-share-recap`). An `offer`, of
// `sharing.js`, is what the member can do of it besides.
import { onPage } from 'kotbo/page';
import { saveFile } from 'kotbo/save-file';
import { YEAR } from 'kotbo/wrapped-stories';

/** `drawn()` gives the `blob` of the slide and its file's `name`. */
export let shareSlide;

/** `drawn(shape)` gives the picture of the recap as `portrait`, `wide` or `list`. */
export let shareRecap;

const nameOf = (shape) => `wrapped-${YEAR}-${shape}.png`;

/** `data:` and not `blob:`: the one the page's policy lets a picture have. */
const addressOf = (blob) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(reader.result);
  reader.onerror = () => reject(reader.error);
  reader.readAsDataURL(blob);
});

onPage('#wrapped-share-slide', (ofSlide) => {
  const ofRecap = document.getElementById('wrapped-share-recap');
  const shapes = [...ofRecap.querySelectorAll('[name="shape"]')];
  const buttons = [...document.querySelectorAll('[data-shares]')];
  /** Draws the open picture: `(shape) => Blob`, or `() => { blob, name }` for a slide. */
  let draw = null;
  let offered = null;

  async function save(shape) {
    if (ofSlide.open) {
      const { blob, name } = await draw();
      saveFile(name, blob);
    } else saveFile(nameOf(shape), await draw(shape));
  }

  /** Through what the device shares files with, else on Discord, else saved. */
  async function transfer(shape) {
    const file = new File([await draw(shape)], nameOf(shape), { type: 'image/png' });
    if (navigator.canShare?.({ files: [file] })) await navigator.share({ files: [file], title: `Kotbo Wrapped ${YEAR}` });
    else if (offered?.send) offered.send();
    else saveFile(file.name, file);
  }

  for (const button of buttons) {
    button.addEventListener('click', async () => {
      const dialog = button.closest('dialog');
      const error = dialog.querySelector('[data-share-error]');
      const shape = shapes.find(({ checked }) => checked).value;
      error.hidden = true;
      for (const one of buttons) one.disabled = true;
      button.setAttribute('aria-busy', 'true');
      try {
        await (button.dataset.shares === 'transfer' ? transfer(shape) : save(shape));
      } catch (failure) {
        // Given up by the member in the device's own sheet.
        error.hidden = failure?.name === 'AbortError';
      } finally {
        for (const one of buttons) one.disabled = false;
        button.removeAttribute('aria-busy');
      }
    });
  }

  function open(dialog, drawn, offer) {
    draw = drawn;
    offered = offer;
    for (const row of dialog.querySelectorAll('[data-share-row]')) row.hidden = true;
    offer?.show(dialog);
    dialog.querySelector('[data-share-error]').hidden = true;
    dialog.showModal();
  }

  shareSlide = (drawn, offer = null) => open(ofSlide, drawn, offer);

  shareRecap = async (drawn, offer = null) => {
    const previews = [...ofRecap.querySelectorAll('[data-preview]')];
    for (const preview of previews) preview.hidden = true;
    open(ofRecap, drawn, offer);
    for (const preview of previews) {
      try {
        const address = await addressOf(await drawn(preview.dataset.preview));
        if (draw !== drawn) return;
        preview.src = address;
        preview.hidden = false;
      } catch {
        // Without its preview, the shape can still be saved.
      }
    }
  };
});
