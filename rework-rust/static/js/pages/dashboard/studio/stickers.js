// The maker of stickers, as `Stickers.svelte`: `components/studio/sticker.js` draws it,
// this makes a PNG of it, to download or for the bot to add to the server.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';
import { addressOf, base64Of, download, painted, pngOf } from 'kotbo/studio-image-files';
import { STICKER_SIZE } from 'kotbo/studio-sticker-drawing';

/** Discord refuses a heavier one. */
const HEAVIEST = 512 * 1024;
const SHORTEST = 2;

onPage('[data-stickers]', (page) => {
  const said = JSON.parse(page.dataset.texts);
  const part = (name) => page.querySelector(`[data-${name}]`);
  const [name, tag, create, save, count] = ['sticker-name', 'sticker-tag', 'creates', 'downloads', 'places-said'].map(part);
  let places = page.dataset.places ? JSON.parse(page.dataset.places) : null;
  let drawing = { svg: '', isEmpty: true };
  let isBusy = false;

  function show() {
    const isFull = places !== null && places.used >= places.total;
    const isNamed = [name, tag].every(({ value }) => value.trim().length >= SHORTEST);
    part('full').hidden = !isFull;
    count.hidden = places === null;
    if (places) count.textContent = count.dataset.placesSaid.replace('{used}', places.used).replace('{total}', places.total);
    create.disabled = isBusy || drawing.isEmpty || isFull || !places?.can_upload || !isNamed;
    create.toggleAttribute('aria-busy', isBusy);
    save.disabled = isBusy || drawing.isEmpty;
  }

  /** Has `use` do something with the image, the buttons waiting for it. */
  async function make(use) {
    isBusy = true;
    show();
    try {
      const image = await pngOf(await painted(addressOf(drawing.svg), STICKER_SIZE, STICKER_SIZE));
      if (image.size > HEAVIEST) notices.error(said.too_heavy);
      else await use(image);
    } catch {
      notices.error(said.unrendered);
    }
    isBusy = false;
    show();
  }

  async function addToServer(image) {
    const data = await base64Of(image);
    try {
      const { used, total, canUpload } = await send('POST', page.dataset.stickers, { name: name.value.trim(), tags: tag.value.trim(), data });
      places = { used, total, can_upload: canUpload };
      notices.success(said.created);
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : said.failed);
    }
  }

  page.addEventListener('studio:sticker', ({ detail }) => {
    drawing = detail;
    show();
  });
  for (const field of [name, tag]) field.addEventListener('input', show);
  create.addEventListener('click', () => make(addToServer));
  save.addEventListener('click', () => make((image) => download(image, `${name.value.trim() || 'sticker'}.png`)));
  show();
});
